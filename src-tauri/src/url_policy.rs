use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartUrlError {
    Blank,
    ContainsWhitespace,
    InvalidFormat,
    UnsupportedScheme,
    MissingHost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlBlockReason {
    Blank,
    RelativeOrInvalid,
    InvalidScheme,
    UnsafeScheme(String),
    InvalidHttp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlAction {
    OpenInApp(String),
    Block(UrlBlockReason),
}

fn has_explicit_scheme(input: &str) -> bool {
    let Some(colon_index) = input.find(':') else {
        return false;
    };
    if colon_index == 0 {
        return false;
    }
    input[..colon_index]
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

pub fn normalize_start_url(raw: &str) -> Result<String, StartUrlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(StartUrlError::Blank);
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(StartUrlError::ContainsWhitespace);
    }

    let with_scheme = if trimmed.contains("://") || has_explicit_scheme(trimmed) {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&with_scheme).map_err(|_| StartUrlError::InvalidFormat)?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(StartUrlError::UnsupportedScheme);
    }
    let host = parsed.host_str().unwrap_or("").trim();
    if host.is_empty() {
        return Err(StartUrlError::MissingHost);
    }
    Ok(parsed.to_string())
}

pub fn is_persistable_last_url(raw: Option<&str>) -> bool {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    let scheme = parsed.scheme();
    (scheme == "http" || scheme == "https") && parsed.host_str().is_some_and(|h| !h.is_empty())
}

pub fn classify_url(raw: &str) -> UrlAction {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return UrlAction::Block(UrlBlockReason::Blank);
    }

    let Some(colon_index) = trimmed.find(':') else {
        return UrlAction::Block(UrlBlockReason::RelativeOrInvalid);
    };
    if colon_index == 0 {
        return UrlAction::Block(UrlBlockReason::RelativeOrInvalid);
    }

    let scheme = trimmed[..colon_index].to_ascii_lowercase();
    if !scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return UrlAction::Block(UrlBlockReason::InvalidScheme);
    }

    match scheme.as_str() {
        "about" => {
            let lower = trimmed.to_ascii_lowercase();
            if lower == "about:blank" || lower == "about:srcdoc" {
                UrlAction::OpenInApp(trimmed.to_string())
            } else {
                UrlAction::Block(UrlBlockReason::UnsafeScheme(scheme))
            }
        }
        "blob" => {
            let inner = trimmed.split_once(':').map(|(_, rest)| rest).unwrap_or("");
            if is_persistable_last_url(Some(inner)) {
                UrlAction::OpenInApp(trimmed.to_string())
            } else {
                UrlAction::Block(UrlBlockReason::UnsafeScheme(scheme))
            }
        }
        "javascript" | "data" | "file" | "content" => {
            UrlAction::Block(UrlBlockReason::UnsafeScheme(scheme))
        }
        "http" | "https" => {
            if is_persistable_last_url(Some(trimmed)) {
                UrlAction::OpenInApp(trimmed.to_string())
            } else {
                UrlAction::Block(UrlBlockReason::InvalidHttp)
            }
        }
        _ => UrlAction::Block(UrlBlockReason::UnsafeScheme(scheme)),
    }
}

pub fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) <= 0x1F {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_adds_https_scheme_when_missing() {
        assert_eq!(
            normalize_start_url("instagram.com"),
            Ok("https://instagram.com/".to_string())
        );
        assert_eq!(
            normalize_start_url("  https://example.com/login  "),
            Ok("https://example.com/login".to_string())
        );
    }

    #[test]
    fn normalize_rejects_blank_whitespace_and_unsafe_schemes() {
        assert_eq!(normalize_start_url("   "), Err(StartUrlError::Blank));
        assert_eq!(
            normalize_start_url("https://exa mple.com"),
            Err(StartUrlError::ContainsWhitespace)
        );
        assert_eq!(
            normalize_start_url("javascript:alert(1)"),
            Err(StartUrlError::UnsupportedScheme)
        );
        assert_eq!(
            normalize_start_url("file:///etc/passwd"),
            Err(StartUrlError::UnsupportedScheme)
        );
        assert_eq!(
            normalize_start_url("https://"),
            Err(StartUrlError::InvalidFormat)
        );
    }

    #[test]
    fn is_persistable_last_url_accepts_only_http_https_with_host() {
        assert!(is_persistable_last_url(Some("https://threads.net/@user")));
        assert!(is_persistable_last_url(Some("http://localhost:3000")));
        assert!(!is_persistable_last_url(None));
        assert!(!is_persistable_last_url(Some("about:blank")));
        assert!(!is_persistable_last_url(Some("javascript:void(0)")));
    }

    #[test]
    fn classify_url_blocks_unsafe_schemes_and_allows_http_https_and_about_blank() {
        assert_eq!(
            classify_url("https://example.com/path"),
            UrlAction::OpenInApp("https://example.com/path".to_string())
        );
        assert_eq!(
            classify_url("about:blank"),
            UrlAction::OpenInApp("about:blank".to_string())
        );
        assert_eq!(
            classify_url("javascript:alert(1)"),
            UrlAction::Block(UrlBlockReason::UnsafeScheme("javascript".to_string()))
        );
        assert_eq!(
            classify_url("data:text/html,hi"),
            UrlAction::Block(UrlBlockReason::UnsafeScheme("data".to_string()))
        );
        assert_eq!(
            classify_url("   "),
            UrlAction::Block(UrlBlockReason::Blank)
        );
        assert_eq!(
            classify_url("/relative/path"),
            UrlAction::Block(UrlBlockReason::RelativeOrInvalid)
        );
    }

    #[test]
    fn sanitize_filename_strips_paths_and_invalid_chars() {
        assert_eq!(sanitize_filename("../../evil:name?.png"), "evil_name_.png");
        assert_eq!(sanitize_filename("   "), "download");
    }
}
