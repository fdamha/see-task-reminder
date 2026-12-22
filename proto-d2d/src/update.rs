//! Updater: read `latest.json` from the newest GitHub release, download the installer,
//! verify its signature and run it. Everything runs off the UI thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use windows::core::{w, HSTRING};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK,
    MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MESSAGEBOX_STYLE,
};

use crate::{system, window};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MANIFEST_URL: &str = "https://github.com/fdamha/see-task-reminder/releases/latest/download/latest.json";
const DOWNLOAD_PREFIX: &str = "https://github.com/fdamha/see-task-reminder/releases/download/";
/// Public half of the release signing key; the same one the Tauri app has in `tauri.conf.json`.
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDk1OEExRjY2MTgwRTRENkUKUldSdVRRNFlaaCtLbFlnY0RDWXZNTTRGT3FiN0RXb2NSTHkxVmFMRC9iK3ZHV2M3NC9uanZLNTYK";
const MAX_BYTES: usize = 50 * 1024 * 1024;
const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(serde::Deserialize)]
struct Manifest {
    version: String,
    platforms: std::collections::HashMap<String, Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    url: String,
    signature: String,
}

struct Release {
    version: String,
    url: String,
    signature: String,
}

fn parse_version(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let out = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(out)
}

/// The release in `json`, only when it is newer than `current`.
fn newer_release(json: &str, current: &str) -> Result<Option<Release>, String> {
    let mut m: Manifest = serde_json::from_str(json).map_err(|e| format!("latest.json rusak: {e}"))?;
    let new = parse_version(&m.version).ok_or("Versi di latest.json tidak dikenali")?;
    if parse_version(current).is_some_and(|cur| new <= cur) {
        return Ok(None);
    }
    let asset = m
        .platforms
        .remove("windows-x86_64-nsis")
        .or_else(|| m.platforms.remove("windows-x86_64"))
        .ok_or("Rilis ini tidak punya installer Windows")?;
    if !asset.url.starts_with(DOWNLOAD_PREFIX) || asset.url.contains("..") {
        return Err("Alamat unduhan tidak dikenali".into());
    }
    let version = m.version.trim_start_matches('v').to_owned();
    Ok(Some(Release { version, url: asset.url, signature: asset.signature }))
}

fn decode(b64: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// `signature` must be ours over `data`, and signed for exactly `version`: the manifest itself
/// is not signed, so without this an old installer could be offered as a new one.
fn verify(data: &[u8], signature: &str, pubkey: &str, version: &str) -> Result<(), String> {
    let key = PublicKey::decode(&decode(pubkey)?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&decode(signature)?).map_err(|e| e.to_string())?;
    key.verify(data, &sig, true).map_err(|_| "Tanda tangan unduhan tidak cocok".to_string())?;
    let signed = sig.trusted_comment().split('\t').find_map(|f| f.strip_prefix("version:"));
    if signed != Some(version) {
        return Err("Tanda tangan bukan untuk versi ini".into());
    }
    Ok(())
}

fn get(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("see-updater")
            .https_only(true)
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|e| e.to_string())?;
        let mut res = client
            .get(url)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("Gagal mengunduh: {e}"))?;
        let mut out = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|e| format!("Unduhan terputus: {e}"))? {
            if out.len() + chunk.len() > limit {
                return Err("Unduhan terlalu besar".to_string());
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    })
}

fn check() -> Result<Option<Release>, String> {
    let body = get(MANIFEST_URL, 64 * 1024)?;
    newer_release(&String::from_utf8_lossy(&body), VERSION)
}

/// Download, verify and start the installer. It waits for this process to end, so quit next.
fn install(release: &Release) -> Result<(), String> {
    let data = get(&release.url, MAX_BYTES)?;
    verify(&data, &release.signature, PUBKEY, &release.version)?;
    let dir = std::env::temp_dir().join("SeeTaskReminder-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("SeeTaskReminder_{}_x64-setup.exe", release.version));
    std::fs::write(&path, &data).map_err(|e| format!("Gagal menyimpan installer: {e}"))?;
    // passive (progress bar only), update in place, start the app again
    std::process::Command::new(&path)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| format!("Gagal menjalankan installer: {e}"))?;
    Ok(())
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    let body = HSTRING::from(text);
    // SAFETY: body and caption are valid NUL-terminated wide strings for the call.
    let res = unsafe { MessageBoxW(None, &body, w!("See Task Reminder"), style | MB_TOPMOST | MB_SETFOREGROUND) };
    res == IDYES
}

/// "Cek update" chosen by the user: every outcome is answered with a message box.
pub fn check_now(hwnd: isize) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        match check() {
            Ok(None) => {
                ask(&format!("Sudah versi terbaru ({VERSION})."), MB_OK | MB_ICONINFORMATION);
            }
            Ok(Some(release)) => {
                let question = format!("Versi {} tersedia (terpasang {VERSION}). Unduh dan pasang sekarang?", release.version);
                if ask(&question, MB_YESNO | MB_ICONQUESTION) {
                    match install(&release) {
                        Ok(()) => window::post_update(hwnd, window::UpdateNote::Quit),
                        Err(e) => {
                            ask(&e, MB_OK | MB_ICONWARNING);
                        }
                    }
                }
            }
            Err(e) => {
                ask(&e, MB_OK | MB_ICONWARNING);
            }
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Silent daily check: only a tray notification, never while a full-screen app is in front.
pub fn watch(hwnd: isize) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            if matches!(check(), Ok(Some(_))) && !system::fullscreen_busy() {
                window::post_update(hwnd, window::UpdateNote::Available);
            }
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(version: &str, url: &str) -> String {
        format!(r#"{{"version":"{version}","platforms":{{"windows-x86_64":{{"url":"{url}","signature":"s"}}}}}}"#)
    }

    #[test]
    fn only_a_newer_release_from_our_repo_is_offered() {
        let ok = format!("{DOWNLOAD_PREFIX}v0.7.0/x.exe");
        assert_eq!(newer_release(&manifest("0.7.0", &ok), "0.6.0").unwrap().unwrap().version, "0.7.0");
        assert!(newer_release(&manifest("0.6.0", &ok), "0.6.0").unwrap().is_none());
        assert!(newer_release(&manifest("0.5.9", &ok), "0.6.0").unwrap().is_none());
        assert!(newer_release(&manifest("0.10.0", &ok), "0.9.0").unwrap().is_some());
        assert!(newer_release(&manifest("0.7.0", "https://example.com/x.exe"), "0.6.0").is_err());
        assert!(newer_release("not json", "0.6.0").is_err());
    }

    /// Checks a real signed installer; run by CI with `--ignored` and these variables set.
    #[test]
    #[ignore]
    fn verify_release_artifact() {
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
        let data = std::fs::read(var("SEE_ARTIFACT")).unwrap();
        let sig = std::fs::read_to_string(var("SEE_ARTIFACT_SIG")).unwrap();
        // a throwaway key in pull requests; the built-in one for a real release
        let key = std::env::var("SEE_PUBKEY").unwrap_or_else(|_| PUBKEY.into());
        verify(&data, &sig, &key, VERSION).unwrap();
        assert!(verify(&data, &sig, &key, "9.9.9").is_err());
        let mut tampered = data.clone();
        tampered[0] ^= 1;
        assert!(verify(&tampered, &sig, &key, VERSION).is_err());
    }
}
