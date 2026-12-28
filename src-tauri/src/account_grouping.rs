use crate::models::{Account, AccountGroupingMode, AccountSection};
use std::collections::HashMap;
use url::Url;

pub fn detect_service_label(raw_url: Option<&str>) -> Option<String> {
    let trimmed = raw_url.map(str::trim).filter(|s| !s.is_empty())?;
    let parsed = Url::parse(trimmed).ok()?;
    let host = parsed
        .host_str()?
        .to_ascii_lowercase();
    let stripped = host
        .strip_prefix("www.")
        .unwrap_or(&host);
    let stripped = stripped
        .strip_prefix("m.")
        .unwrap_or(stripped);
    let stripped = stripped
        .strip_prefix("mobile.")
        .unwrap_or(stripped);
    if stripped.is_empty() {
        return None;
    }

    let label = match stripped {
        h if h == "instagram.com" || h.ends_with(".instagram.com") => "Instagram",
        h if h == "threads.net"
            || h.ends_with(".threads.net")
            || h == "threads.com"
            || h.ends_with(".threads.com") =>
        {
            "Threads"
        }
        h if h == "facebook.com"
            || h.ends_with(".facebook.com")
            || h == "fb.com"
            || h.ends_with(".fb.com") =>
        {
            "Facebook"
        }
        h if h == "youtube.com" || h.ends_with(".youtube.com") || h == "youtu.be" => "YouTube",
        h if h == "x.com" || h == "twitter.com" || h.ends_with(".twitter.com") => "X",
        h if h == "tiktok.com" || h.ends_with(".tiktok.com") => "TikTok",
        "chatgpt.com" | "chat.openai.com" => "ChatGPT",
        "claude.ai" => "Claude",
        "gemini.google.com" => "Gemini",
        h if h == "google.com" || h.ends_with(".google.com") => "Google",
        other => other,
    };

    Some(label.to_string())
}

pub fn filter_accounts(
    accounts: &[Account],
    query: &str,
    selected_group: Option<&str>,
) -> Vec<Account> {
    let q = query.trim().to_ascii_lowercase();
    let group_filter = selected_group.map(str::trim).filter(|s| !s.is_empty());

    accounts
        .iter()
        .filter(|acc| {
            let group_ok = match group_filter {
                None => true,
                Some(g) => acc.group.as_deref().map(str::trim) == Some(g),
            };
            if !group_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            acc.display_name.to_lowercase().contains(&q)
                || acc.group.as_deref().unwrap_or("").to_lowercase().contains(&q)
                || acc.start_url.as_deref().unwrap_or("").to_lowercase().contains(&q)
                || acc.last_url.as_deref().unwrap_or("").to_lowercase().contains(&q)
                || acc.note.as_deref().unwrap_or("").to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

pub fn build_sections(
    accounts: &[Account],
    global_start_url: Option<&str>,
    mode: AccountGroupingMode,
) -> Vec<AccountSection> {
    if mode == AccountGroupingMode::None {
        return vec![AccountSection {
            key: "all".to_string(),
            label: None,
            accounts: accounts.to_vec(),
        }];
    }

    let mode_prefix = match mode {
        AccountGroupingMode::ByGroup => "BY_GROUP",
        AccountGroupingMode::ByService => "BY_SERVICE",
        AccountGroupingMode::None => "NONE",
    };

    let mut map: HashMap<String, (Option<String>, Vec<Account>)> = HashMap::new();
    for account in accounts {
        let label = match mode {
            AccountGroupingMode::ByGroup => account
                .group
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            AccountGroupingMode::ByService => {
                let effective = account
                    .start_url
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| account.last_url.as_deref().filter(|s| !s.trim().is_empty()))
                    .or(global_start_url);
                detect_service_label(effective)
            }
            AccountGroupingMode::None => None,
        };
        let key = match &label {
            Some(l) => format!("{mode_prefix}:{l}"),
            None => format!("{mode_prefix}:__none__"),
        };
        map.entry(key)
            .or_insert_with(|| (label, Vec::new()))
            .1
            .push(account.clone());
    }

    let mut entries: Vec<(String, Option<String>, Vec<Account>)> = map
        .into_iter()
        .map(|(k, (l, v))| (k, l, v))
        .collect();

    entries.sort_by(|a, b| {
        let a_none = a.1.is_none();
        let b_none = b.1.is_none();
        a_none.cmp(&b_none).then_with(|| {
            a.1.as_deref()
                .unwrap_or("")
                .to_lowercase()
                .cmp(&b.1.as_deref().unwrap_or("").to_lowercase())
        })
    });

    entries
        .into_iter()
        .map(|(key, label, accounts)| AccountSection {
            key,
            label,
            accounts,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_account(
        id: &str,
        name: &str,
        group: Option<&str>,
        start_url: Option<&str>,
        note: Option<&str>,
    ) -> Account {
        Account {
            id: id.to_string(),
            display_name: name.to_string(),
            start_url: start_url.map(|s| s.to_string()),
            last_url: None,
            sort_order: 0,
            group: group.map(|s| s.to_string()),
            note: note.map(|s| s.to_string()),
            desktop_ua: false,
        }
    }

    #[test]
    fn detect_service_label_maps_known_sites_and_strips_prefixes() {
        assert_eq!(detect_service_label(Some("https://www.instagram.com/")), Some("Instagram".into()));
        assert_eq!(detect_service_label(Some("https://www.threads.net/")), Some("Threads".into()));
        assert_eq!(detect_service_label(Some("https://threads.com/")), Some("Threads".into()));
        assert_eq!(detect_service_label(Some("https://m.facebook.com/")), Some("Facebook".into()));
        assert_eq!(detect_service_label(Some("https://youtu.be/abc")), Some("YouTube".into()));
        assert_eq!(detect_service_label(Some("https://x.com/home")), Some("X".into()));
        assert_eq!(detect_service_label(Some("https://chat.openai.com")), Some("ChatGPT".into()));
        assert_eq!(detect_service_label(Some("https://custom.example.org/app")), Some("custom.example.org".into()));
        assert_eq!(detect_service_label(None), None);
    }

    #[test]
    fn filter_accounts_matches_name_group_url_note_case_insensitively() {
        let accounts = vec![
            sample_account("1", "工作主帳", Some("Work"), Some("https://instagram.com"), Some("billing@corp.com")),
            sample_account("2", "個人", Some("Life"), Some("https://youtube.com"), None),
        ];

        assert_eq!(filter_accounts(&accounts, "IG", None).len(), 0);
        assert_eq!(filter_accounts(&accounts, "instagram", None).len(), 1);
        assert_eq!(filter_accounts(&accounts, "BILLING", None).len(), 1);
        assert_eq!(filter_accounts(&accounts, "", Some("Life")).len(), 1);
        assert_eq!(filter_accounts(&accounts, "工作", Some("Life")).len(), 0);
    }

    #[test]
    fn build_sections_groups_and_puts_none_last() {
        let accounts = vec![
            sample_account("1", "A", None, Some("https://www.instagram.com"), None),
            sample_account("2", "B", Some("Work"), Some("https://threads.net"), None),
            sample_account("3", "C", Some("Life"), None, None),
        ];

        let flat = build_sections(&accounts, Some("https://www.youtube.com"), AccountGroupingMode::None);
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].accounts.len(), 3);

        let by_group = build_sections(&accounts, None, AccountGroupingMode::ByGroup);
        let group_labels: Vec<Option<&str>> = by_group.iter().map(|s| s.label.as_deref()).collect();
        assert_eq!(group_labels, vec![Some("Life"), Some("Work"), None]);

        let by_service = build_sections(&accounts, Some("https://www.youtube.com"), AccountGroupingMode::ByService);
        let svc_labels: Vec<Option<&str>> = by_service.iter().map(|s| s.label.as_deref()).collect();
        assert_eq!(svc_labels, vec![Some("Instagram"), Some("Threads"), Some("YouTube")]);
    }
}
