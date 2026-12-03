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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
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
    #[serde(default)]
    pub card_layouts: HashMap<String, HashMap<String, CardLayout>>,
    #[serde(default)]
    pub all_tab_order: Vec<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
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
}
