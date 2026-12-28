use crate::cloud::CloudSettings;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipItem {
    pub(crate) id: String,
    pub(crate) clip_type: String,
    pub(crate) content_hash: String,
    pub(crate) display_name: Option<String>,
    pub(crate) preview_text: String,
    pub(crate) text: String,
    pub(crate) source_app: Option<String>,
    pub(crate) last_captured_at: String,
    pub(crate) favorite_count: i64,
    pub(crate) is_pinned: bool,
    #[serde(default)]
    pub(crate) pin_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Category {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) color: String,
    pub(crate) sort_order: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CategoryItem {
    pub(crate) id: String,
    pub(crate) category_id: String,
    pub(crate) clip_snapshot_id: String,
    pub(crate) clip_type: String,
    pub(crate) content_hash: String,
    pub(crate) display_name: Option<String>,
    pub(crate) preview_text: String,
    pub(crate) text: String,
    pub(crate) sort_order: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) sync_state: String,
    pub(crate) is_pinned: bool,
    #[serde(default)]
    pub(crate) pin_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CategoryWithItem {
    pub(crate) category: Category,
    pub(crate) item: CategoryItem,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ClipUpdate {
    Clip(ClipItem),
    CategoryItem(CategoryItem),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipPage {
    pub(crate) clips: Vec<ClipItem>,
    pub(crate) has_more: bool,
    pub(crate) total_count: usize,
    pub(crate) all_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppSettings {
    pub(crate) shortcut: String,
    pub(crate) app_center_shortcut: String,
    pub(crate) document_shortcut: String,
    pub(crate) authenticator_shortcut: String,
    pub(crate) capture_shortcut: String,
    pub(crate) retention_days: i64,
    pub(crate) append_copy_timeout_minutes: i64,
    #[cfg(target_os = "macos")]
    #[serde(default)]
    pub(crate) show_dock_icon: bool,
    pub(crate) panel_open_behavior: String,
    pub(crate) panel_layout: String,
    pub(crate) ocr_mode: String,
    pub(crate) language: String,
    pub(crate) cloud: CloudSettings,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MfaAccount {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) issuer: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) secret: String,
    pub(crate) algorithm: String,
    pub(crate) digits: i64,
    pub(crate) period: i64,
    pub(crate) source_uri: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) last_used_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MfaAccountInput {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) issuer: Option<String>,
    #[serde(default)]
    pub(crate) description: Option<String>,
    pub(crate) secret: String,
    #[serde(default)]
    pub(crate) algorithm: Option<String>,
    #[serde(default)]
    pub(crate) digits: Option<i64>,
    #[serde(default)]
    pub(crate) period: Option<i64>,
    #[serde(default)]
    pub(crate) source_uri: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct CapturedClipboardItem {
    pub(crate) clip_type: String,
    pub(crate) content_hash: String,
    pub(crate) preview_text: String,
    pub(crate) text: String,
    pub(crate) image_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipboardCaptured {
    pub(crate) clip: ClipItem,
    pub(crate) clip_total_count: usize,
    pub(crate) was_inserted: bool,
}

const CLOUD_SYNC_TYPES: [&str; 4] = ["text", "link", "color", "html"];

pub(crate) fn is_syncable_clip_type(clip_type: &str) -> bool {
    CLOUD_SYNC_TYPES.contains(&clip_type)
}
