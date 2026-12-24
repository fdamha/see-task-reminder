use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

pub fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub notes: Option<String>,
    /// Local calendar date in YYYY-MM-DD format.
    pub due_date: Option<String>,
    pub parent_id: Option<String>,
    pub completed: bool,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum OfflineOp {
    #[serde(rename_all = "camelCase")]
    CreateTask {
        temp_id: String,
        project_id: String,
        title: String,
        due_date: Option<String>,
        #[serde(default)]
        notes: Option<String>,
        #[serde(default)]
        parent_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    CompleteTask {
        project_id: String,
        task_id: String,
    },
    #[serde(rename_all = "camelCase")]
    UncompleteTask {
        project_id: String,
        task_id: String,
    },
    #[serde(rename_all = "camelCase")]
    DeleteTask {
        project_id: String,
        task_id: String,
    },
    #[serde(rename_all = "camelCase")]
    UpdateTask {
        project_id: String,
        task_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notes: Option<String>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "deserialize_double_option"
        )]
        due: Option<Option<String>>,
    },
    #[serde(rename_all = "camelCase")]
    MoveTask {
        #[serde(default)]
        id: String,
        project_id: String,
        task_id: String,
        #[serde(default)]
        destination_project_id: Option<String>,
        #[serde(default)]
        previous_task_id: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FailedOp {
    pub op: OfflineOp,
    pub reason: String,
    pub failed_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CardLayout {
    pub col_span: u8,
    pub row_span: u8,
}

pub const DEFAULT_THEME_MODE: &str = "system";

pub fn validate_theme_mode(raw: &str) -> Result<&'static str, String> {
    match raw {
        "system" => Ok("system"),
        "light" => Ok("light"),
        "dark" => Ok("dark"),
        _ => Err(format!("Invalid theme mode: {raw}")),
    }
}

pub fn normalize_theme_mode(raw: Option<&str>) -> &'static str {
    raw.and_then(|s| validate_theme_mode(s).ok())
        .unwrap_or(DEFAULT_THEME_MODE)
}

fn default_theme_mode() -> String {
    DEFAULT_THEME_MODE.to_string()
}

fn deserialize_theme_mode<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(normalize_theme_mode(raw.as_ref().and_then(|v| v.as_str())).to_string())
}

/// An app a task is linked to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppLink {
    /// AppUserModelID of the window, else the exe file name in lower case.
    pub key: String,
    /// Name to show; never the raw key.
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppCache {
    pub projects: Vec<Project>,
    pub tasks: Vec<TaskItem>,
    pub expanded_projects: HashMap<String, bool>,
    #[serde(default)]
    pub project_colors: HashMap<String, String>,
    pub last_used_project_id: Option<String>,
    pub last_synced_at: Option<String>,
    pub offline_queue: Vec<OfflineOp>,
    #[serde(default)]
    pub failed_ops: Vec<FailedOp>,
    pub auth_expired: bool,
    #[serde(default)]
    pub notch_y_ratio: Option<f64>,
    #[serde(default)]
    pub starred_task_ids: Vec<String>,
    /// Task id -> local "HH:MM". Google Tasks only keeps the date.
    #[serde(default)]
    pub task_times: HashMap<String, String>,
    /// Task id -> local "YYYY-MM-DDTHH:MM" when it was made (or first seen here).
    #[serde(default)]
    pub task_created: HashMap<String, String>,
    /// Task id -> name of the work file the note is attached to. Kept on this laptop only.
    #[serde(default)]
    pub task_files: HashMap<String, String>,
    /// Task id -> app the note is attached to. Kept on this laptop only.
    #[serde(default)]
    pub task_apps: HashMap<String, AppLink>,
    /// Task id -> project folder the note is attached to. Kept on this laptop only.
    #[serde(default)]
    pub task_folders: HashMap<String, String>,
    #[serde(default)]
    pub card_layouts: HashMap<String, HashMap<String, CardLayout>>,
    #[serde(default)]
    pub all_tab_order: Vec<String>,
    #[serde(
        default = "default_theme_mode",
        deserialize_with = "deserialize_theme_mode"
    )]
    pub theme_mode: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for AppCache {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            tasks: Vec::new(),
            expanded_projects: HashMap::new(),
            project_colors: HashMap::new(),
            last_used_project_id: None,
            last_synced_at: None,
            offline_queue: Vec::new(),
            failed_ops: Vec::new(),
            auth_expired: false,
            notch_y_ratio: None,
            starred_task_ids: Vec::new(),
            task_times: HashMap::new(),
            task_created: HashMap::new(),
            task_files: HashMap::new(),
            task_apps: HashMap::new(),
            task_folders: HashMap::new(),
            card_layouts: HashMap::new(),
            all_tab_order: Vec::new(),
            theme_mode: default_theme_mode(),
            extra: serde_json::Map::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WriteResult {
    pub cache: AppCache,
    pub queued_offline: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_cache_preserves_unknown_fields_on_roundtrip() {
        let cache: AppCache =
            serde_json::from_str(r#"{"futureField": 1}"#).expect("deserialize AppCache");
        let json = serde_json::to_string(&cache).expect("serialize AppCache");
        let value: serde_json::Value = serde_json::from_str(&json).expect("parse serialized JSON");
        assert_eq!(value.get("futureField"), Some(&serde_json::json!(1)));
    }

    #[test]
    fn theme_mode_validation_and_normalization() {
        for mode in ["system", "light", "dark"] {
            assert_eq!(validate_theme_mode(mode), Ok(mode));
            assert_eq!(normalize_theme_mode(Some(mode)), mode);
        }
        for invalid in ["", "auto", "LIGHT", " dark ", "sepia"] {
            assert!(validate_theme_mode(invalid).is_err());
            assert_eq!(normalize_theme_mode(Some(invalid)), DEFAULT_THEME_MODE);
        }
        assert_eq!(normalize_theme_mode(None), DEFAULT_THEME_MODE);
    }

    #[test]
    fn app_cache_theme_mode_defaults_normalizes_and_roundtrips() {
        assert_eq!(AppCache::default().theme_mode, "system");

        let legacy: AppCache = serde_json::from_str(r#"{"projects":[]}"#).expect("legacy json");
        assert_eq!(legacy.theme_mode, "system");

        for raw in [
            r#"{"themeMode":"invalid"}"#,
            r#"{"themeMode":null}"#,
            r#"{"themeMode":123}"#,
        ] {
            let parsed: AppCache = serde_json::from_str(raw).expect("invalid themeMode fallback");
            assert_eq!(parsed.theme_mode, "system");
        }

        for mode in ["system", "light", "dark"] {
            let cache = AppCache {
                theme_mode: mode.to_string(),
                ..AppCache::default()
            };
            let json = serde_json::to_string(&cache).expect("serialize cache");
            let value: serde_json::Value = serde_json::from_str(&json).expect("parse json");
            assert_eq!(value.get("themeMode"), Some(&serde_json::json!(mode)));
            let decoded: AppCache = serde_json::from_str(&json).expect("deserialize cache");
            assert_eq!(decoded, cache);
        }
    }
}
