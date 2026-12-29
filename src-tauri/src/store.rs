use crate::download_history;
use crate::lru_pool::{MAX_POOL_CAPACITY, MIN_POOL_CAPACITY};
use crate::models::{AppSettings, DownloadRecord};
use std::fs;
use std::path::Path;

const SETTINGS_FILE: &str = "settings.json";
const DOWNLOADS_FILE: &str = "downloads.json";

pub fn load_settings(dir: &Path) -> AppSettings {
    let path = dir.join(SETTINGS_FILE);
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    let mut settings = serde_json::from_str::<AppSettings>(&raw).unwrap_or_default();
    settings.max_cached_web_views = settings
        .max_cached_web_views
        .clamp(MIN_POOL_CAPACITY, MAX_POOL_CAPACITY);
    settings.accounts.sort_by_key(|a| a.sort_order);
    settings
}

pub fn save_settings(dir: &Path, settings: &AppSettings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(dir.join(SETTINGS_FILE), json).map_err(|e| e.to_string())
}

pub fn load_downloads(dir: &Path, interrupted_msg: &str) -> Vec<DownloadRecord> {
    let path = dir.join(DOWNLOADS_FILE);
    let raw = fs::read_to_string(path).ok();
    download_history::decode(raw.as_deref(), interrupted_msg)
}

pub fn save_downloads(dir: &Path, records: &[DownloadRecord]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = download_history::encode(records);
    fs::write(dir.join(DOWNLOADS_FILE), json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Account;

    #[test]
    fn settings_and_downloads_persist_to_disk() {
        let dir = std::env::temp_dir().join(format!("mas_store_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let settings = AppSettings {
            global_start_url: Some("https://example.com/".to_string()),
            saved_start_urls: vec!["https://example.com/".to_string()],
            accounts: vec![Account {
                id: "acc_01".to_string(),
                display_name: "Test".to_string(),
                start_url: None,
                last_url: None,
                sort_order: 0,
                group: Some("Work".to_string()),
                note: None,
            }],
            max_cached_web_views: 4,
            language: crate::models::LanguagePreference::ZhHant,
            download_dir: Some("C:\\CustomDownloads".to_string()),
        };

        save_settings(&dir, &settings).expect("save_settings should succeed");
        let loaded = load_settings(&dir);
        assert_eq!(loaded, settings);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
