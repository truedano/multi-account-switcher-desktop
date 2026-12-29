use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub display_name: String,
    pub start_url: Option<String>,
    pub last_url: Option<String>,
    pub sort_order: usize,
    pub group: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LanguagePreference {
    #[default]
    System,
    ZhHant,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub global_start_url: Option<String>,
    pub saved_start_urls: Vec<String>,
    pub accounts: Vec<Account>,
    pub max_cached_web_views: usize,
    #[serde(default)]
    pub language: LanguagePreference,
    #[serde(default)]
    pub download_dir: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            global_start_url: None,
            saved_start_urls: Vec::new(),
            accounts: Vec::new(),
            max_cached_web_views: crate::lru_pool::DEFAULT_POOL_CAPACITY,
            language: LanguagePreference::System,
            download_dir: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccountGroupingMode {
    #[default]
    None,
    ByGroup,
    ByService,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSection {
    pub key: String,
    pub label: Option<String>,
    pub accounts: Vec<Account>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DownloadItemStatus {
    InProgress,
    Completed,
    Failed,
}

/// Persisted download history item. Explicitly excludes the raw source URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub id: String,
    pub filename: String,
    pub status: DownloadItemStatus,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub file_path: Option<String>,
    pub mime_type: Option<String>,
    pub error_message: Option<String>,
    pub updated_at_millis: u64,
}
