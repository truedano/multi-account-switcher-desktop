use crate::models::{Account, AppSettings};
use crate::url_policy::normalize_start_url;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const FORMAT_ID: &str = "multi-account-switcher-backup";
pub const CURRENT_VERSION: i32 = 1;
pub const MAX_BACKUP_BYTES: usize = 1024 * 1024;
pub const MAX_ACCOUNTS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupAccountEntry {
    pub display_name: String,
    pub start_url: Option<String>,
    pub group: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBackupData {
    pub global_start_url: Option<String>,
    pub saved_start_urls: Vec<String>,
    pub accounts: Vec<BackupAccountEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BackupDecodeError {
    InvalidJson,
    UnsupportedFormat,
    UnsupportedVersion,
    TooLarge,
    TooManyAccounts,
    EmptyBackup,
}

/// Encodes settings in the exact Android AccountBackupCodec v1 schema.
/// Explicitly excludes lastUrl, cookies, login states, and passwords.
pub fn encode(settings: &AppSettings) -> String {
    let mut sorted = settings.accounts.clone();
    sorted.sort_by_key(|a| a.sort_order);

    let accounts_json: Vec<Value> = sorted
        .into_iter()
        .map(|account| {
            json!({
                "displayName": account.display_name,
                "group": account.group,
                "startUrl": account.start_url,
                "note": account.note,
                "sortOrder": account.sort_order,
            })
        })
        .collect();

    let root = json!({
        "format": FORMAT_ID,
        "version": CURRENT_VERSION,
        "globalStartUrl": settings.global_start_url,
        "savedStartUrls": settings.saved_start_urls,
        "accounts": accounts_json,
    });

    serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".to_string())
}

fn opt_non_blank_str(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn decode(raw_json: &str) -> Result<AccountBackupData, BackupDecodeError> {
    if raw_json.len() > MAX_BACKUP_BYTES {
        return Err(BackupDecodeError::TooLarge);
    }
    let cleaned = raw_json.strip_prefix('\u{FEFF}').unwrap_or(raw_json).trim();
    let root: Value = serde_json::from_str(cleaned).map_err(|_| BackupDecodeError::InvalidJson)?;
    if !root.is_object() {
        return Err(BackupDecodeError::InvalidJson);
    }

    if root.get("format").and_then(Value::as_str) != Some(FORMAT_ID) {
        return Err(BackupDecodeError::UnsupportedFormat);
    }
    if root.get("version").and_then(Value::as_i64) != Some(i64::from(CURRENT_VERSION)) {
        return Err(BackupDecodeError::UnsupportedVersion);
    }

    let normalized_global = opt_non_blank_str(&root, "globalStartUrl")
        .and_then(|raw| normalize_start_url(&raw).ok());

    let mut saved_list: Vec<String> = Vec::new();
    if let Some(arr) = root.get("savedStartUrls").and_then(Value::as_array) {
        for item in arr {
            let Some(raw) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Ok(normalized) = normalize_start_url(raw) else {
                continue;
            };
            if !saved_list.contains(&normalized) {
                saved_list.push(normalized);
            }
        }
    }
    if let Some(global) = &normalized_global {
        if !saved_list.contains(global) {
            saved_list.insert(0, global.clone());
        }
    }

    let mut parsed_accounts: Vec<(i64, BackupAccountEntry)> = Vec::new();
    if let Some(arr) = root.get("accounts").and_then(Value::as_array) {
        if arr.len() > MAX_ACCOUNTS {
            return Err(BackupDecodeError::TooManyAccounts);
        }
        for (i, obj) in arr.iter().enumerate() {
            if !obj.is_object() {
                continue;
            }
            let Some(display_name) = opt_non_blank_str(obj, "displayName") else {
                continue;
            };
            let start_url = opt_non_blank_str(obj, "startUrl")
                .and_then(|raw| normalize_start_url(&raw).ok());
            let group = opt_non_blank_str(obj, "group");
            let note = opt_non_blank_str(obj, "note");
            let sort_order = obj
                .get("sortOrder")
                .and_then(Value::as_i64)
                .unwrap_or(i as i64);
            parsed_accounts.push((
                sort_order,
                BackupAccountEntry {
                    display_name,
                    start_url,
                    group,
                    note,
                },
            ));
        }
    }

    parsed_accounts.sort_by_key(|(order, _)| *order);
    let ordered_accounts: Vec<BackupAccountEntry> = parsed_accounts
        .into_iter()
        .map(|(_, entry)| entry)
        .collect();

    if ordered_accounts.is_empty() && saved_list.is_empty() {
        return Err(BackupDecodeError::EmptyBackup);
    }

    Ok(AccountBackupData {
        global_start_url: normalized_global.or_else(|| saved_list.first().cloned()),
        saved_start_urls: saved_list,
        accounts: ordered_accounts,
    })
}

pub fn to_accounts(entries: &[BackupAccountEntry]) -> Vec<Account> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| Account {
            id: format!("acc_{:02}", index + 1),
            display_name: entry.display_name.clone(),
            start_url: entry.start_url.clone(),
            last_url: None,
            sort_order: index,
            group: entry.group.clone(),
            note: entry.note.clone(),
            desktop_ua: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_and_decode_round_trips_android_compatible_format_without_secrets() {
        let settings = AppSettings {
            global_start_url: Some("https://example.com/".to_string()),
            saved_start_urls: vec![
                "https://example.com/".to_string(),
                "https://muse.ai/".to_string(),
            ],
            accounts: vec![
                Account {
                    id: "acc_02".to_string(),
                    display_name: "工作".to_string(),
                    start_url: Some("https://muse.ai/".to_string()),
                    last_url: Some("https://muse.ai/private?token=secret".to_string()),
                    sort_order: 1,
                    group: Some("Work".to_string()),
                    note: Some("主工作信箱".to_string()),
                    desktop_ua: true,
                },
                Account {
                    id: "acc_01".to_string(),
                    display_name: "個人".to_string(),
                    start_url: None,
                    last_url: Some("https://example.com/inbox".to_string()),
                    sort_order: 0,
                    group: None,
                    note: None,
                    desktop_ua: false,
                },
            ],
            ..AppSettings::default()
        };

        let json = encode(&settings);
        assert!(!json.contains("lastUrl"));
        assert!(!json.contains("token=secret"));
        assert!(!json.contains("cookie"));
        assert!(!json.contains("password"));

        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["format"], FORMAT_ID);
        assert_eq!(parsed["version"], CURRENT_VERSION);
        assert_eq!(parsed["accounts"][0]["displayName"], "個人");
        assert_eq!(parsed["accounts"][0]["sortOrder"], 0);
        assert_eq!(parsed["accounts"][1]["displayName"], "工作");
        assert_eq!(parsed["accounts"][1]["group"], "Work");

        let decoded = decode(&format!("\u{FEFF}{json}")).expect("round-trip decode should succeed");
        assert_eq!(decoded.global_start_url.as_deref(), Some("https://example.com/"));
        assert_eq!(decoded.saved_start_urls.len(), 2);
        assert_eq!(decoded.accounts.len(), 2);
        assert_eq!(decoded.accounts[0].display_name, "個人");
        assert_eq!(decoded.accounts[0].start_url, None);
        assert_eq!(decoded.accounts[1].display_name, "工作");
        assert_eq!(decoded.accounts[1].note.as_deref(), Some("主工作信箱"));

        let mapped = to_accounts(&decoded.accounts);
        assert_eq!(mapped[0].id, "acc_01");
        assert_eq!(mapped[1].id, "acc_02");
        assert_eq!(mapped[1].sort_order, 1);
    }

    #[test]
    fn decode_filters_unsafe_urls_and_rejects_invalid_payloads() {
        assert_eq!(decode("{not-json"), Err(BackupDecodeError::InvalidJson));
        assert_eq!(
            decode(&json!({ "format": "other", "version": 1 }).to_string()),
            Err(BackupDecodeError::UnsupportedFormat)
        );
        assert_eq!(
            decode(&json!({ "format": FORMAT_ID, "version": 99 }).to_string()),
            Err(BackupDecodeError::UnsupportedVersion)
        );

        let with_unsafe = json!({
            "format": FORMAT_ID,
            "version": 1,
            "globalStartUrl": "javascript:alert(1)",
            "savedStartUrls": ["file:///etc/passwd", "https://safe.example.com"],
            "accounts": [
                {
                    "displayName": "Safe",
                    "startUrl": "javascript:void(0)"
                }
            ]
        })
        .to_string();

        let decoded = decode(&with_unsafe).expect("unsafe URLs should be filtered out");
        assert_eq!(decoded.global_start_url.as_deref(), Some("https://safe.example.com/"));
        assert_eq!(decoded.saved_start_urls, vec!["https://safe.example.com/".to_string()]);
        assert_eq!(decoded.accounts[0].start_url, None);
    }

    #[test]
    fn decode_rejects_too_many_accounts_empty_and_too_large() {
        let too_many: Vec<_> = (0..=MAX_ACCOUNTS)
            .map(|i| json!({ "displayName": format!("Acc {i}") }))
            .collect();
        let res = decode(
            &json!({
                "format": FORMAT_ID,
                "version": 1,
                "accounts": too_many
            })
            .to_string(),
        );
        assert_eq!(res, Err(BackupDecodeError::TooManyAccounts));

        let empty = json!({
            "format": FORMAT_ID,
            "version": 1,
            "accounts": [],
            "savedStartUrls": []
        })
        .to_string();
        assert_eq!(decode(&empty), Err(BackupDecodeError::EmptyBackup));

        let oversized = "x".repeat(MAX_BACKUP_BYTES + 1);
        assert_eq!(decode(&oversized), Err(BackupDecodeError::TooLarge));
    }
}
