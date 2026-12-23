use std::fmt;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::storage;

const CREDENTIALS_FILE_NAME: &str = "credentials.json";
const TOKENS_FILE_NAME: &str = "tokens.json";
const TOKENS_TMP_FILE_NAME: &str = "tokens.json.tmp";

const DEFAULT_AUTH_URI: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
const OAUTH_SCOPES: &str =
    "https://www.googleapis.com/auth/tasks";

const TOKEN_EXPIRY_SKEW_SECS: i64 = 60;
const OAUTH_CALLBACK_TIMEOUT_SECS: u64 = 180;
const CALLBACK_POLL_INTERVAL_MS: u64 = 50;
const MAX_CALLBACK_REQUEST_BYTES: usize = 8192;

static TOKENS_WRITE_LOCK: Mutex<()> = Mutex::new(());
static LOGIN_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static REFRESH_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    MissingCredentials(String),
    AuthExpired(String),
    Network(String),
    Other(String),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCredentials(msg)
            | Self::AuthExpired(msg)
            | Self::Network(msg)
            | Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for AuthError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuthCredentials {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub auth_uri: String,
    pub token_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub has_tokens: bool,
    pub auth_expired: bool,
}

#[derive(Deserialize)]
struct RawCredentialsFile {
    installed: Option<RawOAuthClient>,
    web: Option<RawOAuthClient>,
}

#[derive(Deserialize)]
struct RawOAuthClient {
    client_id: Option<String>,
    client_secret: Option<String>,
    auth_uri: Option<String>,
    token_uri: Option<String>,
}

#[derive(Deserialize)]
struct TokenEndpointResponse {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
    scope: Option<String>,
}

#[derive(Deserialize)]
struct TokenEndpointError {
    error: Option<String>,
    error_description: Option<String>,
}

struct LoginGuard;

impl LoginGuard {
    fn acquire() -> Result<Self, AuthError> {
        LOGIN_IN_PROGRESS
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| {
                AuthError::Other(
                    "Proses login Google sedang berjalan. Selesaikan di browser Anda.".to_string(),
                )
            })
    }
}

impl Drop for LoginGuard {
    fn drop(&mut self) {
        LOGIN_IN_PROGRESS.store(false, Ordering::Release);
    }
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn non_empty_trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn parse_credentials_json(contents: &str) -> Result<OAuthCredentials, AuthError> {
    let raw: RawCredentialsFile = serde_json::from_str(contents).map_err(|_| {
        AuthError::MissingCredentials(
            "Format credentials.json tidak valid. Pastikan file berasal dari Google Cloud Console (OAuth Desktop App)."
                .to_string(),
        )
    })?;

    let client = raw.installed.or(raw.web).ok_or_else(|| {
        AuthError::MissingCredentials(
            "credentials.json harus memiliki objek 'installed' atau 'web'.".to_string(),
        )
    })?;

    let client_id = non_empty_trimmed(client.client_id).ok_or_else(|| {
        AuthError::MissingCredentials(
            "credentials.json tidak memiliki 'client_id' yang valid.".to_string(),
        )
    })?;

    let client_secret = non_empty_trimmed(client.client_secret);
    let auth_uri =
        non_empty_trimmed(client.auth_uri).unwrap_or_else(|| DEFAULT_AUTH_URI.to_string());
    let token_uri =
        non_empty_trimmed(client.token_uri).unwrap_or_else(|| DEFAULT_TOKEN_URI.to_string());

    Ok(OAuthCredentials {
        client_id,
        client_secret,
        auth_uri,
        token_uri,
    })
}

fn build_embedded_credentials(
    client_id: Option<&str>,
    client_secret: Option<&str>,
) -> Option<OAuthCredentials> {
    let client_id = non_empty_trimmed(client_id.map(str::to_string))?;
    let client_secret = non_empty_trimmed(client_secret.map(str::to_string));
    Some(OAuthCredentials {
        client_id,
        client_secret,
        auth_uri: DEFAULT_AUTH_URI.to_string(),
        token_uri: DEFAULT_TOKEN_URI.to_string(),
    })
}

fn load_credentials_from_dir_with_fallback(
    dir: &Path,
    embedded_client_id: Option<&str>,
    embedded_client_secret: Option<&str>,
) -> Result<OAuthCredentials, AuthError> {
    let path = dir.join(CREDENTIALS_FILE_NAME);
    let contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            if let Some(creds) =
                build_embedded_credentials(embedded_client_id, embedded_client_secret)
            {
                return Ok(creds);
            }
            return Err(AuthError::MissingCredentials(format!(
                "File credentials.json tidak ditemukan di {}. Simpan OAuth Desktop App credentials.json di folder tersebut.",
                dir.display()
            )));
        }
        Err(e) => {
            return Err(AuthError::Other(format!(
                "Gagal membaca credentials.json: {e}"
            )));
        }
    };
    parse_credentials_json(&contents)
}

pub fn load_credentials_from_dir(dir: &Path) -> Result<OAuthCredentials, AuthError> {
    load_credentials_from_dir_with_fallback(
        dir,
        option_env!("GOOGLE_OAUTH_CLIENT_ID"),
        option_env!("GOOGLE_OAUTH_CLIENT_SECRET"),
    )
}

pub fn load_tokens_from_dir(dir: &Path) -> Result<Option<StoredTokens>, AuthError> {
    let path = dir.join(TOKENS_FILE_NAME);
    let contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(AuthError::Other(format!(
                "Gagal membaca tokens.json: {e}"
            )));
        }
    };
    serde_json::from_str(&contents).map(Some).map_err(|_| {
        AuthError::AuthExpired(
            "File tokens.json rusak. Silakan login ulang Google.".to_string(),
        )
    })
}

pub fn save_tokens_to_dir(dir: &Path, tokens: &StoredTokens) -> Result<(), AuthError> {
    let _guard = TOKENS_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    fs::create_dir_all(dir)
        .map_err(|e| AuthError::Other(format!("Gagal membuat folder data aplikasi: {e}")))?;
    // the old app and this one share the temp file name
    let _file_lock = crate::storage::acquire_file_lock(dir, "tokens.lock").map_err(AuthError::Other)?;
    let json = serde_json::to_string_pretty(tokens)
        .map_err(|e| AuthError::Other(format!("Gagal memformat tokens.json: {e}")))?;

    // Atomic sibling temp write + rename avoids partial token files on crash.
    let tmp_path = dir.join(TOKENS_TMP_FILE_NAME);
    let target_path = dir.join(TOKENS_FILE_NAME);
    fs::write(&tmp_path, json)
        .map_err(|e| AuthError::Other(format!("Gagal menulis file sementara token: {e}")))?;
    fs::rename(&tmp_path, &target_path)
        .map_err(|e| AuthError::Other(format!("Gagal menyimpan tokens.json: {e}")))?;
    Ok(())
}

pub fn is_token_valid_at(tokens: &StoredTokens, now_secs: i64) -> bool {
    !tokens.access_token.is_empty() && tokens.expires_at > now_secs + TOKEN_EXPIRY_SKEW_SECS
}

fn generate_random_base64url(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(&buf)
}

pub fn pkce_s256_challenge(code_verifier: &str) -> String {
    let digest = Sha256::digest(code_verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn build_auth_url(
    creds: &OAuthCredentials,
    redirect_uri: &str,
    code_challenge: &str,
    state: &str,
) -> Result<String, AuthError> {
    let mut url = Url::parse(&creds.auth_uri)
        .map_err(|_| AuthError::MissingCredentials("auth_uri pada credentials.json tidak valid.".to_string()))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &creds.client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", OAUTH_SCOPES)
        .append_pair("code_challenge", code_challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");
    Ok(url.into())
}

pub fn parse_oauth_callback_request(
    request_line: &str,
    expected_state: &str,
) -> Result<String, AuthError> {
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method != "GET" || target.is_empty() {
        return Err(AuthError::Other(
            "Permintaan callback OAuth tidak valid.".to_string(),
        ));
    }

    let parsed = Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|_| AuthError::Other("URL callback OAuth tidak dapat dibaca.".to_string()))?;

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = error {
        return Err(AuthError::Other(format!(
            "Login Google ditolak atau dibatalkan ({err})."
        )));
    }

    match state.as_deref() {
        Some(actual) if actual == expected_state => {}
        _ => {
            return Err(AuthError::Other(
                "Validasi state OAuth gagal. Silakan coba login ulang.".to_string(),
            ));
        }
    }

    match code.filter(|c| !c.trim().is_empty()) {
        Some(c) => Ok(c),
        None => Err(AuthError::Other(
            "Kode otorisasi tidak ditemukan pada callback Google.".to_string(),
        )),
    }
}

fn write_http_html(stream: &mut impl Write, status: &str, title: &str, message: &str) {
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title></head>\
         <body style=\"font-family:system-ui,sans-serif;background:#121417;color:#E6EDF3;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;\">\
         <div style=\"max-width:420px;padding:24px;border:1px solid #2D333B;border-radius:10px;background:#1B1F24;text-align:center;\">\
         <h2 style=\"margin:0 0 8px;font-size:18px;\">{title}</h2>\
         <p style=\"margin:0;font-size:14px;color:#9AA4B2;\">{message}</p>\
         </div></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn wait_for_oauth_callback(
    listener: TcpListener,
    expected_state: &str,
    timeout: Duration,
) -> Result<String, AuthError> {
    listener
        .set_nonblocking(true)
        .map_err(|e| AuthError::Other(format!("Gagal mengatur listener OAuth: {e}")))?;

    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

                let mut buf = [0u8; MAX_CALLBACK_REQUEST_BYTES];
                let read_len = match stream.read(&mut buf) {
                    Ok(n) if n > 0 => n,
                    _ => continue,
                };
                let request = String::from_utf8_lossy(&buf[..read_len]);
                let first_line = request.lines().next().unwrap_or("");

                // Browsers often probe /favicon.ico before or alongside the redirect.
                let path = first_line.split_whitespace().nth(1).unwrap_or("");
                if path.starts_with("/favicon.ico") {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }

                let result = parse_oauth_callback_request(first_line, expected_state);
                match &result {
                    Ok(_) => write_http_html(
                        &mut stream,
                        "200 OK",
                        "Login Google Berhasil",
                        "Anda dapat menutup tab ini dan kembali ke See Task.",
                    ),
                    Err(_) => write_http_html(
                        &mut stream,
                        "400 Bad Request",
                        "Login Google Gagal",
                        "Proses otorisasi gagal atau dibatalkan. Anda dapat menutup tab ini dan coba lagi di See Task.",
                    ),
                }
                return result;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(AuthError::Other(
                        "Waktu login Google habis. Silakan coba login ulang.".to_string(),
                    ));
                }
                std::thread::sleep(Duration::from_millis(CALLBACK_POLL_INTERVAL_MS));
            }
            Err(e) => {
                return Err(AuthError::Other(format!(
                    "Gagal menerima callback OAuth: {e}"
                )));
            }
        }
    }
}

pub fn classify_token_endpoint_error(status: StatusCode, body: &str) -> AuthError {
    // Busy, not refused: callers may queue the write and try again.
    if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
        return AuthError::Network(format!(
            "Token endpoint Google sedang sibuk (HTTP {}).",
            status.as_u16()
        ));
    }
    if let Ok(parsed) = serde_json::from_str::<TokenEndpointError>(body) {
        if parsed.error.as_deref() == Some("invalid_grant") {
            return AuthError::AuthExpired(
                "Sesi Google habis (invalid_grant). Silakan login ulang.".to_string(),
            );
        }
        if let Some(err) = parsed.error {
            let desc = parsed
                .error_description
                .map(|d| format!(": {d}"))
                .unwrap_or_default();
            return AuthError::Other(format!("OAuth Google gagal ({err}{desc})."));
        }
    }
    AuthError::Other(format!(
        "Token endpoint Google mengembalikan status HTTP {}.",
        status.as_u16()
    ))
}

fn build_http_client() -> Result<reqwest::Client, AuthError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| AuthError::Network(format!("Gagal membuat klien HTTP: {e}")))
}

async fn exchange_code_for_tokens(
    creds: &OAuthCredentials,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<StoredTokens, AuthError> {
    let client = build_http_client()?;
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", creds.client_id.as_str()),
        ("redirect_uri", redirect_uri),
        ("code_verifier", code_verifier),
    ];
    if let Some(secret) = creds.client_secret.as_deref() {
        form.push(("client_secret", secret));
    }

    let response = client
        .post(&creds.token_uri)
        .form(&form)
        .send()
        .await
        .map_err(|e| AuthError::Network(format!("Gagal menghubungi server OAuth Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| AuthError::Network(format!("Gagal membaca respons OAuth Google: {e}")))?;

    if !status.is_success() {
        return Err(classify_token_endpoint_error(status, &body));
    }

    let parsed: TokenEndpointResponse = serde_json::from_str(&body)
        .map_err(|_| AuthError::Other("Respons token Google tidak valid.".to_string()))?;

    let expires_in = parsed.expires_in.unwrap_or(3600).max(0);
    Ok(StoredTokens {
        access_token: parsed.access_token,
        refresh_token: non_empty_trimmed(parsed.refresh_token),
        expires_at: now_epoch_secs() + expires_in,
        scope: non_empty_trimmed(parsed.scope),
    })
}

async fn refresh_stored_tokens(
    creds: &OAuthCredentials,
    existing: &StoredTokens,
) -> Result<StoredTokens, AuthError> {
    let refresh_token = existing.refresh_token.as_deref().ok_or_else(|| {
        AuthError::AuthExpired(
            "Refresh token tidak tersedia. Silakan login ulang Google.".to_string(),
        )
    })?;

    let client = build_http_client()?;
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", creds.client_id.as_str()),
    ];
    if let Some(secret) = creds.client_secret.as_deref() {
        form.push(("client_secret", secret));
    }

    let response = client
        .post(&creds.token_uri)
        .form(&form)
        .send()
        .await
        .map_err(|e| AuthError::Network(format!("Gagal menyegarkan token Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| AuthError::Network(format!("Gagal membaca respons refresh token: {e}")))?;

    if !status.is_success() {
        return Err(classify_token_endpoint_error(status, &body));
    }

    let parsed: TokenEndpointResponse = serde_json::from_str(&body)
        .map_err(|_| AuthError::Other("Respons refresh token Google tidak valid.".to_string()))?;

    let expires_in = parsed.expires_in.unwrap_or(3600).max(0);
    Ok(StoredTokens {
        access_token: parsed.access_token,
        refresh_token: non_empty_trimmed(parsed.refresh_token)
            .or_else(|| existing.refresh_token.clone()),
        expires_at: now_epoch_secs() + expires_in,
        scope: non_empty_trimmed(parsed.scope).or_else(|| existing.scope.clone()),
    })
}

pub fn mark_auth_expired_in_dir(dir: &Path) -> Result<(), String> {
    storage::update_cache_auth_expired_in_dir(dir, true)
}

pub fn mark_auth_expired() -> Result<(), String> {
    let dir = storage::app_data_dir()?;
    mark_auth_expired_in_dir(&dir)
}

async fn refresh_locked(
    dir: &Path,
    failed_token: Option<&str>,
) -> Result<String, AuthError> {
    // Serialize refreshes so concurrent API calls do not race Google's token endpoint.
    let lock = REFRESH_LOCK.get_or_init(|| tokio::sync::Mutex::new(()));
    let _guard = lock.lock().await;

    let tokens = match load_tokens_from_dir(dir) {
        Ok(Some(t)) => t,
        Ok(None) => {
            let _ = mark_auth_expired_in_dir(dir);
            return Err(AuthError::AuthExpired(
                "Belum login Google. Silakan login ulang.".to_string(),
            ));
        }
        Err(err) => {
            if matches!(err, AuthError::AuthExpired(_)) {
                let _ = mark_auth_expired_in_dir(dir);
            }
            return Err(err);
        }
    };

    let already_replaced = failed_token.is_none_or(|failed| tokens.access_token != failed);
    if already_replaced && is_token_valid_at(&tokens, now_epoch_secs()) {
        return Ok(tokens.access_token);
    }

    let creds = load_credentials_from_dir(dir)?;
    match refresh_stored_tokens(&creds, &tokens).await {
        Ok(updated) => {
            save_tokens_to_dir(dir, &updated)?;
            Ok(updated.access_token)
        }
        Err(err) => {
            if matches!(err, AuthError::AuthExpired(_)) {
                let _ = mark_auth_expired_in_dir(dir);
            }
            Err(err)
        }
    }
}

async fn get_valid_access_token_in_dir(dir: &Path) -> Result<String, AuthError> {
    if let Ok(Some(tokens)) = load_tokens_from_dir(dir) {
        if is_token_valid_at(&tokens, now_epoch_secs()) {
            return Ok(tokens.access_token);
        }
    }

    refresh_locked(dir, None).await
}

pub async fn get_valid_access_token() -> Result<String, AuthError> {
    let dir = storage::app_data_dir().map_err(AuthError::Other)?;
    get_valid_access_token_in_dir(&dir).await
}

pub async fn force_refresh_access_token(failed_token: &str) -> Result<String, AuthError> {
    let dir = storage::app_data_dir().map_err(AuthError::Other)?;
    refresh_locked(&dir, Some(failed_token)).await
}

pub async fn google_login(
    open_url: impl FnOnce(&str) -> Result<(), String>,
) -> Result<AuthStatus, String> {
    let _login_guard = LoginGuard::acquire().map_err(|e| e.to_string())?;
    let dir = storage::app_data_dir()?;
    let creds = load_credentials_from_dir(&dir).map_err(|e| e.to_string())?;

    let code_verifier = generate_random_base64url(48);
    let code_challenge = pkce_s256_challenge(&code_verifier);
    let state = generate_random_base64url(24);

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Gagal membuka port loopback OAuth: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Gagal membaca port loopback OAuth: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}");

    let auth_url = build_auth_url(&creds, &redirect_uri, &code_challenge, &state)
        .map_err(|e| e.to_string())?;

    open_url(&auth_url).map_err(|e| format!("Gagal membuka browser untuk login Google: {e}"))?;

    let expected_state = state.clone();
    let code = tokio::task::spawn_blocking(move || {
        wait_for_oauth_callback(
            listener,
            &expected_state,
            Duration::from_secs(OAUTH_CALLBACK_TIMEOUT_SECS),
        )
    })
    .await
    .map_err(|e| format!("Task callback OAuth terhenti: {e}"))?
    .map_err(|e| e.to_string())?;

    let tokens = exchange_code_for_tokens(&creds, &code, &redirect_uri, &code_verifier)
        .await
        .map_err(|e| e.to_string())?;

    // Hold REFRESH_LOCK while committing fresh tokens so an in-flight refresh cannot overwrite them.
    let lock = REFRESH_LOCK.get_or_init(|| tokio::sync::Mutex::new(()));
    let _refresh_guard = lock.lock().await;
    save_tokens_to_dir(&dir, &tokens).map_err(|e| e.to_string())?;
    storage::update_cache_auth_expired_in_dir(&dir, false)?;

    Ok(AuthStatus {
        has_tokens: true,
        auth_expired: false,
    })
}

pub fn get_auth_status() -> Result<AuthStatus, String> {
    let dir = storage::app_data_dir()?;
    let has_tokens = matches!(
        load_tokens_from_dir(&dir),
        Ok(Some(tokens)) if !tokens.access_token.is_empty() || tokens.refresh_token.is_some()
    );
    let cache = storage::load_cache_from_dir(&dir)?;
    Ok(AuthStatus {
        has_tokens,
        auth_expired: cache.auth_expired,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppCache, OfflineOp, Project, TaskItem};
    use std::path::PathBuf;

    fn block_on<F: std::future::Future>(fut: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build tokio runtime")
            .block_on(fut)
    }

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "see_task_reminder_auth_test_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn pkce_s256_matches_rfc7636_appendix_b_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_s256_challenge(verifier), expected);

        let generated = generate_random_base64url(48);
        assert!((43..=128).contains(&generated.len()));
    }

    #[test]
    fn parse_credentials_supports_installed_and_web_and_rejects_invalid() {
        let installed_json = r#"{
            "installed": {
                "client_id": "123.apps.googleusercontent.com",
                "client_secret": "sec-abc",
                "auth_uri": "https://accounts.google.com/o/oauth2/auth",
                "token_uri": "https://oauth2.googleapis.com/token"
            }
        }"#;
        let creds = parse_credentials_json(installed_json).expect("installed json");
        assert_eq!(creds.client_id, "123.apps.googleusercontent.com");
        assert_eq!(creds.client_secret.as_deref(), Some("sec-abc"));
        assert_eq!(creds.auth_uri, "https://accounts.google.com/o/oauth2/auth");
        assert_eq!(creds.token_uri, "https://oauth2.googleapis.com/token");

        let web_json = r#"{
            "web": {
                "client_id": "web-456.apps.googleusercontent.com"
            }
        }"#;
        let web_creds = parse_credentials_json(web_json).expect("web json");
        assert_eq!(web_creds.client_id, "web-456.apps.googleusercontent.com");
        assert_eq!(web_creds.client_secret, None);
        assert_eq!(web_creds.auth_uri, DEFAULT_AUTH_URI);
        assert_eq!(web_creds.token_uri, DEFAULT_TOKEN_URI);

        assert!(matches!(
            parse_credentials_json("{ invalid"),
            Err(AuthError::MissingCredentials(_))
        ));
        assert!(matches!(
            parse_credentials_json(r#"{"installed": {"client_id": "   "}}"#),
            Err(AuthError::MissingCredentials(_))
        ));

        let empty_dir = make_temp_dir("missing_creds");
        assert!(matches!(
            load_credentials_from_dir(&empty_dir),
            Err(AuthError::MissingCredentials(_))
        ));
        let _ = fs::remove_dir_all(&empty_dir);
    }

    #[test]
    fn parse_oauth_callback_validates_state_and_errors() {
        let ok_req = "GET /?state=abc123&code=auth-code-99&scope=tasks HTTP/1.1";
        assert_eq!(
            parse_oauth_callback_request(ok_req, "abc123").expect("valid callback"),
            "auth-code-99"
        );

        let wrong_state = "GET /?state=wrong&code=auth-code-99 HTTP/1.1";
        assert!(parse_oauth_callback_request(wrong_state, "abc123").is_err());

        let denied = "GET /?error=access_denied&state=abc123 HTTP/1.1";
        let err = parse_oauth_callback_request(denied, "abc123").expect_err("denied");
        assert!(err.to_string().contains("access_denied"));
    }

    #[test]
    fn token_expiry_skew_and_invalid_grant_classification() {
        let tokens = StoredTokens {
            access_token: "tok".to_string(),
            refresh_token: Some("ref".to_string()),
            expires_at: 1_000,
            scope: Some(OAUTH_SCOPES.to_string()),
        };

        assert!(is_token_valid_at(&tokens, 900));
        assert!(!is_token_valid_at(&tokens, 940));
        assert!(!is_token_valid_at(&tokens, 1_050));

        let err = classify_token_endpoint_error(
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#,
        );
        assert!(matches!(err, AuthError::AuthExpired(_)));

        let other = classify_token_endpoint_error(
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_client","error_description":"Unauthorized"}"#,
        );
        assert!(matches!(other, AuthError::Other(_)));
    }

    #[test]
    fn busy_token_endpoint_counts_as_network_error() {
        for status in [
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::SERVICE_UNAVAILABLE,
        ] {
            for body in [r#"{"error":"temporarily_unavailable"}"#, "<html>busy</html>"] {
                let err = classify_token_endpoint_error(status, body);
                assert!(
                    matches!(err, AuthError::Network(_)),
                    "expected Network for {status}, got {err:?}"
                );
            }
        }
    }

    #[test]
    fn atomic_tokens_roundtrip_and_mark_auth_expired_preserves_cache() {
        let dir = make_temp_dir("tokens_and_cache");

        let tokens = StoredTokens {
            access_token: "access-1".to_string(),
            refresh_token: Some("refresh-1".to_string()),
            expires_at: 2_000_000_000,
            scope: Some(OAUTH_SCOPES.to_string()),
        };
        save_tokens_to_dir(&dir, &tokens).expect("save tokens");
        assert!(!dir.join(TOKENS_TMP_FILE_NAME).exists());
        assert_eq!(
            load_tokens_from_dir(&dir).expect("load tokens"),
            Some(tokens)
        );

        let cache = AppCache {
            projects: vec![Project {
                id: "p1".to_string(),
                title: "Proyek Utama".to_string(),
            }],
            tasks: vec![TaskItem {
                id: "t1".to_string(),
                project_id: "p1".to_string(),
                title: "Selesaikan gambar kerja".to_string(),
                notes: None,
                due_date: Some("2026-11-28".to_string()),
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            offline_queue: vec![OfflineOp::CreateTask {
                temp_id: "local-1".to_string(),
                project_id: "p1".to_string(),
                title: "Tugas offline".to_string(),
                due_date: Some("2026-11-28".to_string()),
                notes: None,
                parent_id: None,
            }],
            auth_expired: false,
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &cache).expect("save cache");

        mark_auth_expired_in_dir(&dir).expect("mark auth expired");
        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.auth_expired);
        assert_eq!(after.projects, cache.projects);
        assert_eq!(after.tasks, cache.tasks);
        assert_eq!(after.offline_queue, cache.offline_queue);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_tokens_file_marks_auth_expired_without_wiping_cache() {
        let dir = make_temp_dir("corrupt_tokens");
        fs::write(dir.join(TOKENS_FILE_NAME), "{ invalid json").expect("write corrupt tokens");

        let cache = AppCache {
            offline_queue: vec![OfflineOp::CreateTask {
                temp_id: "offline-1".to_string(),
                project_id: "p1".to_string(),
                title: "Tetap aman".to_string(),
                due_date: None,
                notes: None,
                parent_id: None,
            }],
            auth_expired: false,
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &cache).expect("save cache");

        let err = block_on(get_valid_access_token_in_dir(&dir));
        assert!(matches!(err, Err(AuthError::AuthExpired(_))));

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.auth_expired);
        assert_eq!(after.offline_queue, cache.offline_queue);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn credentials_file_overrides_embedded_fallback_and_missing_falls_back() {
        let dir = make_temp_dir("embedded_creds");

        let missing = load_credentials_from_dir_with_fallback(&dir, None, None);
        assert!(matches!(missing, Err(AuthError::MissingCredentials(_))));

        let embedded = load_credentials_from_dir_with_fallback(
            &dir,
            Some("  embedded-id.apps.googleusercontent.com  "),
            Some(" embedded-secret "),
        )
        .expect("embedded fallback");
        assert_eq!(embedded.client_id, "embedded-id.apps.googleusercontent.com");
        assert_eq!(embedded.client_secret.as_deref(), Some("embedded-secret"));
        assert_eq!(embedded.auth_uri, DEFAULT_AUTH_URI);
        assert_eq!(embedded.token_uri, DEFAULT_TOKEN_URI);

        fs::write(
            dir.join(CREDENTIALS_FILE_NAME),
            r#"{"installed":{"client_id":"local-id","client_secret":"local-secret"}}"#,
        )
        .expect("write local credentials");
        let local = load_credentials_from_dir_with_fallback(
            &dir,
            Some("embedded-id"),
            Some("embedded-secret"),
        )
        .expect("local file should win");
        assert_eq!(local.client_id, "local-id");
        assert_eq!(local.client_secret.as_deref(), Some("local-secret"));

        let _ = fs::remove_dir_all(&dir);
    }
}
