pub mod account_grouping;
pub mod account_orderer;
pub mod backup_codec;
pub mod download_history;
pub mod lru_pool;
pub mod models;
pub mod store;
pub mod url_policy;

use lru_pool::LruPool;
use models::{Account, AppSettings, DownloadItemStatus, DownloadRecord, LanguagePreference};
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::webview::DownloadEvent;
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, AppHandle, Emitter, LogicalPosition,
    LogicalSize, Manager, WebviewUrl, WindowEvent,
};

const MAIN_WINDOW_LABEL: &str = "main";
const SHELL_WEBVIEW_LABEL: &str = "shell";
pub const SIDEBAR_WIDTH: f64 = 292.0;
pub const TOOLBAR_HEIGHT: f64 = 52.0;
const INITIAL_WIDTH: f64 = 1320.0;
const INITIAL_HEIGHT: f64 = 840.0;
const MIN_WIDTH: f64 = 960.0;
const MIN_HEIGHT: f64 = 640.0;

const MOBILE_USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

const DESKTOP_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

struct AppState {
    data_dir: PathBuf,
    settings: Mutex<AppSettings>,
    downloads: Mutex<Vec<DownloadRecord>>,
    pool: Mutex<LruPool<String>>,
    active_id: Mutex<Option<String>>,
    content_visible: Mutex<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppSnapshot {
    settings: AppSettings,
    downloads: Vec<DownloadRecord>,
    active_id: Option<String>,
    warm_ids: Vec<String>,
    reused: bool,
    evicted: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupPreview {
    global_start_url: Option<String>,
    saved_start_urls_count: usize,
    accounts_count: usize,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn sanitize_slot_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "default".to_string()
    } else {
        trimmed.to_string()
    }
}

fn slot_webview_label(account_id: &str) -> String {
    format!("slot-{}", sanitize_slot_id(account_id))
}

/// Deterministic 16-byte identifier reserved for macOS 14+ WKWebsiteDataStore(forIdentifier:).
pub fn derive_store_identifier(account_id: &str) -> [u8; 16] {
    let mut h1 = DefaultHasher::new();
    ("mas-v1-a", account_id).hash(&mut h1);
    let mut h2 = DefaultHasher::new();
    ("mas-v1-b", account_id).hash(&mut h2);

    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&h1.finish().to_be_bytes());
    bytes[8..].copy_from_slice(&h2.finish().to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes
}

fn content_rect_for_window(
    window: &tauri::Window,
) -> Result<(LogicalPosition<f64>, LogicalSize<f64>), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let physical = window.inner_size().map_err(|e| e.to_string())?;
    let logical: LogicalSize<f64> = physical.to_logical(scale);
    let width = (logical.width - SIDEBAR_WIDTH).max(1.0);
    let height = (logical.height - TOOLBAR_HEIGHT).max(1.0);
    Ok((
        LogicalPosition::new(SIDEBAR_WIDTH, TOOLBAR_HEIGHT),
        LogicalSize::new(width, height),
    ))
}

fn layout_child_webviews(window: &tauri::Window, scale: f64, width: f64, height: f64) {
    let logical_w = (width / scale).max(1.0);
    let logical_h = (height / scale).max(1.0);

    if let Some(shell) = window.get_webview(SHELL_WEBVIEW_LABEL) {
        let _ = shell.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = shell.set_size(LogicalSize::new(logical_w, logical_h));
    }

    let content_w = (logical_w - SIDEBAR_WIDTH).max(1.0);
    let content_h = (logical_h - TOOLBAR_HEIGHT).max(1.0);
    for wv in window.webviews() {
        if wv.label().starts_with("slot-") {
            let _ = wv.set_position(LogicalPosition::new(SIDEBAR_WIDTH, TOOLBAR_HEIGHT));
            let _ = wv.set_size(LogicalSize::new(content_w, content_h));
        }
    }
}

fn snapshot_from_state(state: &AppState, reused: bool, evicted: Vec<String>) -> AppSnapshot {
    let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    let downloads = state.downloads.lock().map(|g| g.clone()).unwrap_or_default();
    let active_id = state.active_id.lock().map(|g| g.clone()).unwrap_or(None);
    let warm_ids = state
        .pool
        .lock()
        .map(|g| g.keys_mru_to_lru().into_iter().cloned().collect())
        .unwrap_or_default();
    AppSnapshot {
        settings,
        downloads,
        active_id,
        warm_ids,
        reused,
        evicted,
    }
}

fn next_account_id(accounts: &[Account]) -> String {
    let mut max_num = 0usize;
    for acc in accounts {
        if let Some(rest) = acc.id.strip_prefix("acc_") {
            if let Ok(n) = rest.parse::<usize>() {
                max_num = max_num.max(n);
            }
        }
    }
    format!("acc_{:02}", max_num + 1)
}

fn effective_url_for(account: &Account, global_start_url: Option<&str>) -> Option<String> {
    account
        .last_url
        .as_deref()
        .filter(|s| url_policy::is_persistable_last_url(Some(s)))
        .or_else(|| account.start_url.as_deref().filter(|s| !s.trim().is_empty()))
        .or(global_start_url)
        .map(str::to_string)
}

fn start_url_for(account: &Account, global_start_url: Option<&str>) -> Option<String> {
    account
        .start_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or(global_start_url)
        .map(str::to_string)
}

fn close_slot_webview(window: &tauri::Window, account_id: &str) {
    let label = slot_webview_label(account_id);
    if let Some(wv) = window.get_webview(&label) {
        let _ = wv.close();
    }
}

fn hide_all_slot_webviews(window: &tauri::Window) {
    for wv in window.webviews() {
        if wv.label().starts_with("slot-") {
            let _ = wv.hide();
        }
    }
}

fn create_account_webview(
    app: &AppHandle,
    window: &tauri::Window,
    account: &Account,
    target_url: &str,
) -> Result<tauri::Webview, String> {
    let safe_id = sanitize_slot_id(&account.id);
    let label = slot_webview_label(&safe_id);
    let (pos, size) = content_rect_for_window(window)?;

    let parsed_url: tauri::Url = target_url
        .parse()
        .map_err(|e| format!("Invalid URL '{target_url}': {e}"))?;

    let ua = if account.desktop_ua {
        DESKTOP_USER_AGENT
    } else {
        MOBILE_USER_AGENT
    };

    let app_for_dl = app.clone();
    let mut builder = WebviewBuilder::new(&label, WebviewUrl::External(parsed_url))
        .user_agent(ua)
        .on_download(move |_wv, event| {
            let state = app_for_dl.state::<AppState>();
            match event {
                DownloadEvent::Requested { destination, .. } => {
                    let raw_name = destination
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("download");
                    let filename = url_policy::sanitize_filename(raw_name);
                    let id = format!("dl_{}", now_millis());
                    let record = DownloadRecord {
                        id,
                        filename,
                        status: DownloadItemStatus::InProgress,
                        bytes_downloaded: 0,
                        total_bytes: None,
                        file_path: Some(destination.to_string_lossy().to_string()),
                        mime_type: None,
                        error_message: None,
                        updated_at_millis: now_millis(),
                    };
                    if let Ok(mut list) = state.downloads.lock() {
                        *list = download_history::append_or_update(&list, record);
                        let _ = store::save_downloads(&state.data_dir, &list);
                    }
                    let _ = app_for_dl.emit("downloads-updated", ());
                }
                DownloadEvent::Finished { path, success, .. } => {
                    let file_path_str = path.as_ref().map(|p| p.to_string_lossy().to_string());
                    let filename = path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .map(url_policy::sanitize_filename)
                        .unwrap_or_else(|| "download".to_string());
                    let bytes = path
                        .as_ref()
                        .and_then(|p| std::fs::metadata(p).ok())
                        .map(|m| m.len())
                        .unwrap_or(0);
                    let record = DownloadRecord {
                        id: format!("dl_{}_{}", now_millis(), filename.len()),
                        filename,
                        status: if success {
                            DownloadItemStatus::Completed
                        } else {
                            DownloadItemStatus::Failed
                        },
                        bytes_downloaded: bytes,
                        total_bytes: Some(bytes),
                        file_path: file_path_str,
                        mime_type: None,
                        error_message: if success {
                            None
                        } else {
                            Some("Download failed".to_string())
                        },
                        updated_at_millis: now_millis(),
                    };
                    if let Ok(mut list) = state.downloads.lock() {
                        // Replace latest matching in-progress entry when possible.
                        let existing_id = list
                            .iter()
                            .find(|r| {
                                r.status == DownloadItemStatus::InProgress
                                    && r.filename == record.filename
                            })
                            .map(|r| r.id.clone());
                        let mut updated = record;
                        if let Some(eid) = existing_id {
                            updated.id = eid;
                        }
                        *list = download_history::append_or_update(&list, updated);
                        let _ = store::save_downloads(&state.data_dir, &list);
                    }
                    let _ = app_for_dl.emit("downloads-updated", ());
                }
                _ => {}
            }
            true
        });

    #[cfg(target_os = "windows")]
    {
        let data_dir = app
            .path()
            .app_local_data_dir()
            .map_err(|e| e.to_string())?
            .join("profiles")
            .join(&safe_id);
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        builder = builder.data_directory(data_dir);
    }

    #[cfg(target_os = "macos")]
    {
        builder = builder.data_store_identifier(derive_store_identifier(&safe_id));
    }

    window
        .add_child(builder, pos, size)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_app_state(state: tauri::State<'_, AppState>) -> Result<AppSnapshot, String> {
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn add_account(
    state: tauri::State<'_, AppState>,
    name: Option<String>,
    start_url: Option<String>,
    group: Option<String>,
    note: Option<String>,
) -> Result<AppSnapshot, String> {
    let normalized_url = match start_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(url_policy::normalize_start_url(raw).map_err(|e| format!("{e:?}"))?),
        None => None,
    };
    let clean_group = group
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let clean_note = note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        let index = settings.accounts.len() + 1;
        let display_name = name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Account {index}"));

        let account = Account {
            id: next_account_id(&settings.accounts),
            display_name,
            start_url: normalized_url,
            last_url: None,
            sort_order: settings.accounts.len(),
            group: clean_group,
            note: clean_note,
            desktop_ua: false,
        };
        settings.accounts.push(account);
        settings.accounts = account_orderer::normalize(&settings.accounts);
        store::save_settings(&state.data_dir, &settings)?;
    }

    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn update_account(
    state: tauri::State<'_, AppState>,
    account_id: String,
    display_name: String,
    start_url: Option<String>,
    group: Option<String>,
    note: Option<String>,
) -> Result<AppSnapshot, String> {
    let trimmed_name = display_name.trim();
    if trimmed_name.is_empty() {
        return Err("Account name cannot be blank".to_string());
    }
    let normalized_url = match start_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(url_policy::normalize_start_url(raw).map_err(|e| format!("{e:?}"))?),
        None => None,
    };
    let clean_group = group
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let clean_note = note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        let Some(acc) = settings.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Account not found".to_string());
        };
        acc.display_name = trimmed_name.to_string();
        if acc.start_url != normalized_url {
            acc.start_url = normalized_url;
            acc.last_url = None;
        }
        acc.group = clean_group;
        acc.note = clean_note;
        store::save_settings(&state.data_dir, &settings)?;
    }

    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
async fn delete_account(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<AppSnapshot, String> {
    if let Some(window) = app.get_window(MAIN_WINDOW_LABEL) {
        close_slot_webview(&window, &account_id);
    }
    let safe_id = sanitize_slot_id(&account_id);
    if let Ok(mut pool) = state.pool.lock() {
        pool.remove(&safe_id);
    }
    if let Ok(mut active) = state.active_id.lock() {
        if active.as_deref() == Some(account_id.as_str()) {
            *active = None;
        }
    }
    if let Ok(local_dir) = app.path().app_local_data_dir() {
        let profile_dir = local_dir.join("profiles").join(&safe_id);
        let _ = std::fs::remove_dir_all(profile_dir);
    }
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.accounts.retain(|a| a.id != account_id);
        settings.accounts = account_orderer::normalize(&settings.accounts);
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
async fn clear_account_data(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<AppSnapshot, String> {
    if let Some(window) = app.get_window(MAIN_WINDOW_LABEL) {
        close_slot_webview(&window, &account_id);
    }
    let safe_id = sanitize_slot_id(&account_id);
    if let Ok(mut pool) = state.pool.lock() {
        pool.remove(&safe_id);
    }
    if let Ok(mut active) = state.active_id.lock() {
        if active.as_deref() == Some(account_id.as_str()) {
            *active = None;
        }
    }
    if let Ok(local_dir) = app.path().app_local_data_dir() {
        let profile_dir = local_dir.join("profiles").join(&safe_id);
        let _ = std::fs::remove_dir_all(profile_dir);
    }
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        if let Some(acc) = settings.accounts.iter_mut().find(|a| a.id == account_id) {
            acc.last_url = None;
        }
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn reorder_accounts(
    state: tauri::State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<AppSnapshot, String> {
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.accounts = account_orderer::reorder(&settings.accounts, &ordered_ids);
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn add_saved_url(state: tauri::State<'_, AppState>, url: String) -> Result<AppSnapshot, String> {
    let normalized = url_policy::normalize_start_url(&url).map_err(|e| format!("{e:?}"))?;
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        if !settings.saved_start_urls.contains(&normalized) {
            settings.saved_start_urls.push(normalized.clone());
        }
        if settings.global_start_url.is_none() {
            settings.global_start_url = Some(normalized);
        }
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn set_global_start_url(
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<AppSnapshot, String> {
    let normalized = url_policy::normalize_start_url(&url).map_err(|e| format!("{e:?}"))?;
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        let changed = settings.global_start_url.as_deref() != Some(normalized.as_str());
        if !settings.saved_start_urls.contains(&normalized) {
            settings.saved_start_urls.push(normalized.clone());
        }
        settings.global_start_url = Some(normalized);
        if changed {
            for acc in &mut settings.accounts {
                if acc.start_url.as_deref().is_none_or(|s| s.trim().is_empty()) {
                    acc.last_url = None;
                }
            }
        }
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn remove_saved_url(
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<AppSnapshot, String> {
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.saved_start_urls.retain(|u| u != &url);
        if settings.global_start_url.as_deref() == Some(url.as_str()) {
            settings.global_start_url = settings.saved_start_urls.first().cloned();
        }
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
async fn set_max_cached_webviews(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    limit: usize,
) -> Result<AppSnapshot, String> {
    let clamped = limit.clamp(lru_pool::MIN_POOL_CAPACITY, lru_pool::MAX_POOL_CAPACITY);
    let evicted = {
        let mut pool = state.pool.lock().map_err(|_| "pool lock poisoned")?;
        pool.set_capacity(clamped)
    };
    if let Some(window) = app.get_window(MAIN_WINDOW_LABEL) {
        for evicted_id in &evicted {
            close_slot_webview(&window, evicted_id);
        }
    }
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.max_cached_web_views = clamped;
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, evicted))
}

#[tauri::command]
fn set_language(
    state: tauri::State<'_, AppState>,
    language: LanguagePreference,
) -> Result<AppSnapshot, String> {
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.language = language;
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
async fn switch_account(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<AppSnapshot, String> {
    let (account, global_url) = {
        let settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        let acc = settings
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "Account not found".to_string())?;
        (acc, settings.global_start_url.clone())
    };

    let target_url = effective_url_for(&account, global_url.as_deref())
        .ok_or_else(|| "MISSING_START_URL".to_string())?;

    let safe_id = sanitize_slot_id(&account.id);
    let label = slot_webview_label(&safe_id);
    let window = app
        .get_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "Main window not found".to_string())?;

    hide_all_slot_webviews(&window);
    let (pos, size) = content_rect_for_window(&window)?;

    let reused = if let Some(existing) = window.get_webview(&label) {
        let _ = existing.set_position(pos);
        let _ = existing.set_size(size);
        existing.show().map_err(|e| e.to_string())?;
        let _ = existing.set_focus();
        true
    } else {
        let created = create_account_webview(&app, &window, &account, &target_url)?;
        let _ = created.set_focus();
        false
    };

    let evicted = {
        let mut pool = state.pool.lock().map_err(|_| "pool lock poisoned")?;
        pool.touch(safe_id)
    };
    for evicted_id in &evicted {
        close_slot_webview(&window, evicted_id);
    }

    *state.active_id.lock().map_err(|_| "active lock poisoned")? = Some(account.id.clone());
    *state
        .content_visible
        .lock()
        .map_err(|_| "visible lock poisoned")? = true;

    Ok(snapshot_from_state(&state, reused, evicted))
}

#[tauri::command]
fn set_content_visible(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    visible: bool,
) -> Result<(), String> {
    *state
        .content_visible
        .lock()
        .map_err(|_| "visible lock poisoned")? = visible;
    let Some(window) = app.get_window(MAIN_WINDOW_LABEL) else {
        return Ok(());
    };
    if !visible {
        hide_all_slot_webviews(&window);
        return Ok(());
    }
    let active_id = state.active_id.lock().map_err(|_| "active lock poisoned")?.clone();
    if let Some(id) = active_id {
        let label = slot_webview_label(&id);
        if let Some(wv) = window.get_webview(&label) {
            let (pos, size) = content_rect_for_window(&window)?;
            let _ = wv.set_position(pos);
            let _ = wv.set_size(size);
            let _ = wv.show();
        }
    }
    Ok(())
}

#[tauri::command]
fn nav_back(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let active_id = state.active_id.lock().map_err(|_| "active lock poisoned")?.clone();
    if let (Some(id), Some(window)) = (active_id, app.get_window(MAIN_WINDOW_LABEL)) {
        if let Some(wv) = window.get_webview(&slot_webview_label(&id)) {
            let _ = wv.eval("window.history.back();");
        }
    }
    Ok(())
}

#[tauri::command]
fn nav_reload(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let active_id = state.active_id.lock().map_err(|_| "active lock poisoned")?.clone();
    if let (Some(id), Some(window)) = (active_id, app.get_window(MAIN_WINDOW_LABEL)) {
        if let Some(wv) = window.get_webview(&slot_webview_label(&id)) {
            let _ = wv.eval("window.location.reload();");
        }
    }
    Ok(())
}

#[tauri::command]
fn nav_home(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let active_id = state.active_id.lock().map_err(|_| "active lock poisoned")?.clone();
    let Some(id) = active_id else {
        return Ok(());
    };
    let target_url = {
        let settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings
            .accounts
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| start_url_for(a, settings.global_start_url.as_deref()))
    };
    if let (Some(url), Some(window)) = (target_url, app.get_window(MAIN_WINDOW_LABEL)) {
        if let Some(wv) = window.get_webview(&slot_webview_label(&id)) {
            if let Ok(parsed) = url.parse() {
                let _ = wv.navigate(parsed);
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn toggle_account_ua(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<AppSnapshot, String> {
    let (updated_account, global_url) = {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        let Some(acc) = settings.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Account not found".to_string());
        };
        acc.desktop_ua = !acc.desktop_ua;
        let cloned = acc.clone();
        let global = settings.global_start_url.clone();
        store::save_settings(&state.data_dir, &settings)?;
        (cloned, global)
    };

    // Recreate the WebView so the new User-Agent applies immediately.
    if let Some(window) = app.get_window(MAIN_WINDOW_LABEL) {
        let safe_id = sanitize_slot_id(&updated_account.id);
        let label = slot_webview_label(&safe_id);
        let current_url = window
            .get_webview(&label)
            .and_then(|wv| wv.url().ok())
            .map(|u| u.to_string())
            .filter(|s| url_policy::is_persistable_last_url(Some(s)))
            .or_else(|| effective_url_for(&updated_account, global_url.as_deref()));

        close_slot_webview(&window, &updated_account.id);
        if let Some(url) = current_url {
            let is_active = state
                .active_id
                .lock()
                .map(|g| g.as_deref() == Some(updated_account.id.as_str()))
                .unwrap_or(false);
            let is_visible = state.content_visible.lock().map(|g| *g).unwrap_or(false);
            let wv = create_account_webview(&app, &window, &updated_account, &url)?;
            if !(is_active && is_visible) {
                let _ = wv.hide();
            }
        }
    }

    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn clear_finished_downloads(state: tauri::State<'_, AppState>) -> Result<AppSnapshot, String> {
    {
        let mut list = state.downloads.lock().map_err(|_| "downloads lock poisoned")?;
        list.retain(|r| r.status == DownloadItemStatus::InProgress);
        store::save_downloads(&state.data_dir, &list)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn open_downloads_folder(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .download_dir()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn export_backup_json(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
    Ok(backup_codec::encode(&settings))
}

#[tauri::command]
fn preview_backup_json(raw_json: String) -> Result<BackupPreview, String> {
    let data = backup_codec::decode(&raw_json).map_err(|e| format!("{e:?}"))?;
    Ok(BackupPreview {
        global_start_url: data.global_start_url,
        saved_start_urls_count: data.saved_start_urls.len(),
        accounts_count: data.accounts.len(),
    })
}

#[tauri::command]
fn apply_backup_json(
    state: tauri::State<'_, AppState>,
    raw_json: String,
) -> Result<AppSnapshot, String> {
    let data = backup_codec::decode(&raw_json).map_err(|e| format!("{e:?}"))?;
    {
        let mut settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
        settings.global_start_url = data.global_start_url;
        settings.saved_start_urls = data.saved_start_urls;
        settings.accounts = backup_codec::to_accounts(&data.accounts);
        store::save_settings(&state.data_dir, &settings)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .expect("failed to resolve app_local_data_dir");
            let settings = store::load_settings(&data_dir);
            let downloads = store::load_downloads(&data_dir, "Interrupted (app closed)");
            let pool = LruPool::new(settings.max_cached_web_views);

            app.manage(AppState {
                data_dir,
                settings: Mutex::new(settings),
                downloads: Mutex::new(downloads),
                pool: Mutex::new(pool),
                active_id: Mutex::new(None),
                content_visible: Mutex::new(false),
            });

            let window = WindowBuilder::new(app, MAIN_WINDOW_LABEL)
                .title("Multi-Account Switcher")
                .inner_size(INITIAL_WIDTH, INITIAL_HEIGHT)
                .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
                .build()?;

            let shell_builder =
                WebviewBuilder::new(SHELL_WEBVIEW_LABEL, WebviewUrl::App("index.html".into()));
            window.add_child(
                shell_builder,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT),
            )?;

            let win_for_resize = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::Resized(new_size) = event {
                    if let Ok(scale) = win_for_resize.scale_factor() {
                        layout_child_webviews(
                            &win_for_resize,
                            scale,
                            new_size.width as f64,
                            new_size.height as f64,
                        );
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            add_account,
            update_account,
            delete_account,
            clear_account_data,
            reorder_accounts,
            add_saved_url,
            set_global_start_url,
            remove_saved_url,
            set_max_cached_webviews,
            set_language,
            switch_account,
            set_content_visible,
            nav_back,
            nav_reload,
            nav_home,
            toggle_account_ua,
            clear_finished_downloads,
            open_downloads_folder,
            export_backup_json,
            preview_backup_json,
            apply_backup_json,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_slot_id_normalizes_unsafe_chars() {
        assert_eq!(sanitize_slot_id("Account A"), "account-a");
        assert_eq!(sanitize_slot_id("../evil/path"), "evil-path");
        assert_eq!(sanitize_slot_id("   "), "default");
    }

    #[test]
    fn derive_store_identifier_is_deterministic_and_distinct() {
        let a1 = derive_store_identifier("account-a");
        let a2 = derive_store_identifier("account-a");
        let b = derive_store_identifier("account-b");

        assert_eq!(a1, a2);
        assert_ne!(a1, b);
        assert_eq!(a1[6] >> 4, 4);
        assert_eq!(a1[8] >> 6, 2);
    }
}
