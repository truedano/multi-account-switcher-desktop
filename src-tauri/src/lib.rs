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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::webview::{DownloadEvent, NewWindowFeatures, NewWindowResponse};
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, AppHandle, Emitter, Manager,
    PhysicalPosition, PhysicalSize, Rect, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

static POPUP_SEQ: AtomicU64 = AtomicU64::new(1);

const MAIN_WINDOW_LABEL: &str = "main";
const SHELL_WEBVIEW_LABEL: &str = "shell";
pub const SIDEBAR_WIDTH: f64 = 292.0;
pub const TOOLBAR_HEIGHT: f64 = 52.0;
const INITIAL_WIDTH: f64 = 1320.0;
const INITIAL_HEIGHT: f64 = 840.0;
const MIN_WIDTH: f64 = 960.0;
const MIN_HEIGHT: f64 = 640.0;

struct AppState {
    data_dir: PathBuf,
    settings: Mutex<AppSettings>,
    downloads: Mutex<Vec<DownloadRecord>>,
    pool: Mutex<LruPool<String>>,
    active_id: Mutex<Option<String>>,
    content_visible: Mutex<bool>,
    content_ratios: Mutex<Option<ContentRatios>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ContentRatios {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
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

fn popup_label_prefix(account_id: &str) -> String {
    format!("popup-{}-", sanitize_slot_id(account_id))
}

fn next_popup_label(account_id: &str) -> String {
    let seq = POPUP_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}{}", popup_label_prefix(account_id), seq)
}

fn is_popup_for_account(label: &str, account_id: &str) -> bool {
    label.starts_with(&popup_label_prefix(account_id))
}

fn close_account_popups(app: &AppHandle, account_id: &str) {
    for (label, wv_window) in app.webview_windows() {
        if is_popup_for_account(&label, account_id) {
            let _ = wv_window.close();
        }
    }
}

fn resolve_download_destination(
    configured_dir: Option<&str>,
    original_destination: &std::path::Path,
) -> PathBuf {
    let Some(dir_str) = configured_dir.map(str::trim).filter(|s| !s.is_empty()) else {
        return original_destination.to_path_buf();
    };
    let dir = PathBuf::from(dir_str);
    if !dir.is_absolute() {
        return original_destination.to_path_buf();
    }
    if !dir.exists() && std::fs::create_dir_all(&dir).is_err() {
        return original_destination.to_path_buf();
    }
    let raw_name = original_destination
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download");
    let filename = url_policy::sanitize_filename(raw_name);
    dir.join(filename)
}

fn handle_download_event(
    app: &AppHandle,
    parent_window: Option<&tauri::Window>,
    event: DownloadEvent<'_>,
) -> bool {
    let state = app.state::<AppState>();
    match event {
        DownloadEvent::Requested { destination, .. } => {
            let configured_dir = state
                .settings
                .lock()
                .ok()
                .and_then(|s| s.download_dir.clone());
            let default_target =
                resolve_download_destination(configured_dir.as_deref(), destination);
            let default_name = default_target
                .file_name()
                .and_then(|n| n.to_str())
                .map(url_policy::sanitize_filename)
                .unwrap_or_else(|| "download".to_string());

            let mut dialog = rfd::FileDialog::new().set_file_name(&default_name);
            if let Some(parent_dir) = default_target.parent() {
                dialog = dialog.set_directory(parent_dir);
            }
            if let Some(win) = parent_window {
                dialog = dialog.set_parent(win);
            } else if let Some(main_win) = app.get_window(MAIN_WINDOW_LABEL) {
                dialog = dialog.set_parent(&main_win);
            }

            // Show native Save As dialog directly on the main thread (tauri-plugin-dialog's
            // blocking_save_file deadlocks here because it dispatches back to main thread).
            let Some(chosen_path) = dialog.save_file() else {
                return false;
            };
            *destination = chosen_path;

            if let Some(chosen_dir) = destination.parent() {
                let chosen_dir_str = chosen_dir.to_string_lossy().to_string();
                if let Ok(mut settings) = state.settings.lock() {
                    if settings.download_dir.as_deref() != Some(chosen_dir_str.as_str()) {
                        settings.download_dir = Some(chosen_dir_str);
                        let _ = store::save_settings(&state.data_dir, &settings);
                    }
                }
            }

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
            let _ = app.emit("downloads-updated", ());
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
                let existing_id = list
                    .iter()
                    .find(|r| {
                        r.status == DownloadItemStatus::InProgress
                            && record.file_path.is_some()
                            && r.file_path == record.file_path
                    })
                    .or_else(|| {
                        list.iter().find(|r| {
                            r.status == DownloadItemStatus::InProgress
                                && r.filename == record.filename
                        })
                    })
                    .map(|r| r.id.clone());
                let mut updated = record;
                if let Some(eid) = existing_id {
                    updated.id = eid;
                }
                *list = download_history::append_or_update(&list, updated);
                let _ = store::save_downloads(&state.data_dir, &list);
            }
            let _ = app.emit("downloads-updated", ());
        }
        _ => {}
    }
    true
}

fn create_new_window_response(
    app: &AppHandle,
    account_id: &str,
    account_display_name: &str,
    url: tauri::Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    if !matches!(
        url_policy::classify_url(url.as_str()),
        url_policy::UrlAction::OpenInApp(_)
    ) {
        return NewWindowResponse::Deny;
    }

    let popup_label = next_popup_label(account_id);
    let initial_title = match url.host_str().filter(|h| !h.is_empty()) {
        Some(host) => format!("{account_display_name} — {host}"),
        None => account_display_name.to_string(),
    };

    let nested_app = app.clone();
    let dl_app = app.clone();
    let nested_account_id = account_id.to_string();
    let nested_display_name = account_display_name.to_string();

    let builder = WebviewWindowBuilder::new(app, popup_label, WebviewUrl::External(url))
        .title(initial_title)
        .inner_size(1100.0, 760.0)
        .window_features(features)
        .focused(true)
        .on_document_title_changed(|win, title| {
            let trimmed = title.trim();
            if !trimmed.is_empty() {
                let _ = win.set_title(trimmed);
            }
        })
        .on_download(move |wv, event| {
            let win = wv.window();
            handle_download_event(&dl_app, Some(&win), event)
        })
        .on_new_window(move |nested_url, nested_features| {
            create_new_window_response(
                &nested_app,
                &nested_account_id,
                &nested_display_name,
                nested_url,
                nested_features,
            )
        });

    match builder.build() {
        Ok(window) => NewWindowResponse::Create { window },
        Err(_) => NewWindowResponse::Deny,
    }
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

pub fn compute_content_rect(
    scale: f64,
    physical_w: u32,
    physical_h: u32,
) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let sidebar_px = (SIDEBAR_WIDTH * scale).round() as i32;
    let toolbar_px = (TOOLBAR_HEIGHT * scale).round() as i32;
    let width_px = (physical_w as i32 - sidebar_px).max(1) as u32;
    let height_px = (physical_h as i32 - toolbar_px).max(1) as u32;
    (
        PhysicalPosition::new(sidebar_px, toolbar_px),
        PhysicalSize::new(width_px, height_px),
    )
}

pub fn compute_content_rect_from_ratios(
    ratios: ContentRatios,
    physical_w: u32,
    physical_h: u32,
) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let x = (ratios.left.clamp(0.0, 0.99) * physical_w as f64).round() as i32;
    let y = (ratios.top.clamp(0.0, 0.99) * physical_h as f64).round() as i32;
    let w = ((ratios.width.clamp(0.0, 1.0) * physical_w as f64).round() as u32)
        .min(physical_w.saturating_sub(x as u32))
        .max(1);
    let h = ((ratios.height.clamp(0.0, 1.0) * physical_h as f64).round() as u32)
        .min(physical_h.saturating_sub(y as u32))
        .max(1);
    (PhysicalPosition::new(x, y), PhysicalSize::new(w, h))
}

fn content_rect_for_window(
    window: &tauri::Window,
    ratios: Option<ContentRatios>,
) -> Result<(PhysicalPosition<i32>, PhysicalSize<u32>), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let physical = window.inner_size().map_err(|e| e.to_string())?;
    if let Some(r) = ratios {
        return Ok(compute_content_rect_from_ratios(r, physical.width, physical.height));
    }
    Ok(compute_content_rect(scale, physical.width, physical.height))
}

fn layout_child_webviews(
    window: &tauri::Window,
    scale: f64,
    width: u32,
    height: u32,
    ratios: Option<ContentRatios>,
) {
    if let Some(shell) = window.get_webview(SHELL_WEBVIEW_LABEL) {
        let _ = shell.set_bounds(Rect {
            position: PhysicalPosition::new(0, 0).into(),
            size: PhysicalSize::new(width.max(1), height.max(1)).into(),
        });
    }

    let (pos, size) = match ratios {
        Some(r) => compute_content_rect_from_ratios(r, width, height),
        None => compute_content_rect(scale, width, height),
    };
    for wv in window.webviews() {
        if wv.label().starts_with("slot-") {
            let _ = wv.set_bounds(Rect {
                position: pos.into(),
                size: size.into(),
            });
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
    let ratios = app
        .state::<AppState>()
        .content_ratios
        .lock()
        .ok()
        .and_then(|g| *g);
    let (pos, size) = content_rect_for_window(window, ratios)?;

    let parsed_url: tauri::Url = target_url
        .parse()
        .map_err(|e| format!("Invalid URL '{target_url}': {e}"))?;

    let app_for_dl = app.clone();
    let app_for_nw = app.clone();
    let nw_account_id = safe_id.clone();
    let nw_display_name = account.display_name.clone();
    let mut builder = WebviewBuilder::new(&label, WebviewUrl::External(parsed_url))
        .on_new_window(move |url, features| {
            create_new_window_response(
                &app_for_nw,
                &nw_account_id,
                &nw_display_name,
                url,
                features,
            )
        })
        .on_download(move |wv, event| {
            let win = wv.window();
            handle_download_event(&app_for_dl, Some(&win), event)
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
    close_account_popups(&app, &account_id);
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
    close_account_popups(&app, &account_id);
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
    let ratios = state.content_ratios.lock().ok().and_then(|g| *g);
    let (pos, size) = content_rect_for_window(&window, ratios)?;

    let reused = if let Some(existing) = window.get_webview(&label) {
        let _ = existing.set_bounds(Rect {
            position: pos.into(),
            size: size.into(),
        });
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
            let ratios = state.content_ratios.lock().ok().and_then(|g| *g);
            let (pos, size) = content_rect_for_window(&window, ratios)?;
            let _ = wv.set_bounds(Rect {
                position: pos.into(),
                size: size.into(),
            });
            let _ = wv.show();
        }
    }
    Ok(())
}

#[tauri::command]
fn sync_content_bounds(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let ratios = ContentRatios {
        left,
        top,
        width,
        height,
    };
    *state
        .content_ratios
        .lock()
        .map_err(|_| "content_ratios lock poisoned")? = Some(ratios);

    if let Some(window) = app.get_window(MAIN_WINDOW_LABEL) {
        if let (Ok(scale), Ok(physical)) = (window.scale_factor(), window.inner_size()) {
            let (pos, size) = compute_content_rect_from_ratios(ratios, physical.width, physical.height);
            for wv in window.webviews() {
                if wv.label().starts_with("slot-") {
                    let _ = wv.set_bounds(Rect {
                        position: pos.into(),
                        size: size.into(),
                    });
                }
            }
            let _ = scale;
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
fn clear_finished_downloads(state: tauri::State<'_, AppState>) -> Result<AppSnapshot, String> {
    {
        let mut list = state.downloads.lock().map_err(|_| "downloads lock poisoned")?;
        list.retain(|r| r.status == DownloadItemStatus::InProgress);
        store::save_downloads(&state.data_dir, &list)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn remove_download_record(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<AppSnapshot, String> {
    {
        let mut list = state.downloads.lock().map_err(|_| "downloads lock poisoned")?;
        list.retain(|r| r.id != id);
        store::save_downloads(&state.data_dir, &list)?;
    }
    Ok(snapshot_from_state(&state, false, Vec::new()))
}

#[tauri::command]
fn open_download_file(file_path: String) -> Result<(), String> {
    let path = PathBuf::from(file_path.trim());
    if file_path.trim().is_empty() || !path.is_absolute() || !path.is_file() {
        return Err("FILE_NOT_FOUND".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn reveal_download_file(file_path: String) -> Result<(), String> {
    let path = PathBuf::from(file_path.trim());
    if file_path.trim().is_empty() || !path.is_absolute() {
        return Err("FILE_NOT_FOUND".to_string());
    }
    if path.exists() {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            std::process::Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", path.display()))
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg("-R")
                .arg(&path)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    Err("FILE_NOT_FOUND".to_string())
}

#[tauri::command]
fn export_backup_json(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let settings = state.settings.lock().map_err(|_| "settings lock poisoned")?;
    Ok(backup_codec::encode(&settings))
}

#[tauri::command]
fn write_backup_file(path: String, contents: String) -> Result<String, String> {
    std::fs::write(&path, contents.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[tauri::command]
fn read_backup_file(path: String) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() as usize > backup_codec::MAX_BACKUP_BYTES {
        return Err("TooLarge".to_string());
    }
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
                content_ratios: Mutex::new(None),
            });

            let window = WindowBuilder::new(app, MAIN_WINDOW_LABEL)
                .title("Multi-Account Switcher")
                .inner_size(INITIAL_WIDTH, INITIAL_HEIGHT)
                .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
                .build()?;

            let shell_builder =
                WebviewBuilder::new(SHELL_WEBVIEW_LABEL, WebviewUrl::App("index.html".into()));
            let initial_physical = window
                .inner_size()
                .unwrap_or(PhysicalSize::new(INITIAL_WIDTH as u32, INITIAL_HEIGHT as u32));
            window.add_child(
                shell_builder,
                PhysicalPosition::new(0, 0),
                initial_physical,
            )?;

            let win_for_resize = window.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Resized(new_size) => {
                    if let Ok(scale) = win_for_resize.scale_factor() {
                        let ratios = win_for_resize
                            .app_handle()
                            .state::<AppState>()
                            .content_ratios
                            .lock()
                            .ok()
                            .and_then(|g| *g);
                        layout_child_webviews(
                            &win_for_resize,
                            scale,
                            new_size.width,
                            new_size.height,
                            ratios,
                        );
                    }
                }
                WindowEvent::ScaleFactorChanged {
                    scale_factor,
                    new_inner_size,
                    ..
                } => {
                    let ratios = win_for_resize
                        .app_handle()
                        .state::<AppState>()
                        .content_ratios
                        .lock()
                        .ok()
                        .and_then(|g| *g);
                    layout_child_webviews(
                        &win_for_resize,
                        *scale_factor,
                        new_inner_size.width,
                        new_inner_size.height,
                        ratios,
                    );
                }
                _ => {}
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
            sync_content_bounds,
            nav_back,
            nav_reload,
            nav_home,
            clear_finished_downloads,
            remove_download_record,
            open_download_file,
            reveal_download_file,
            export_backup_json,
            write_backup_file,
            read_backup_file,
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

    #[test]
    fn compute_content_rect_scales_sidebar_and_toolbar_for_dpi() {
        let (pos_100, size_100) = compute_content_rect(1.0, 1320, 840);
        assert_eq!((pos_100.x, pos_100.y), (292, 52));
        assert_eq!((size_100.width, size_100.height), (1028, 788));

        let (pos_125, size_125) = compute_content_rect(1.25, 1650, 1050);
        assert_eq!((pos_125.x, pos_125.y), (365, 65));
        assert_eq!((size_125.width, size_125.height), (1285, 985));

        let (pos_150, size_150) = compute_content_rect(1.5, 1980, 1260);
        assert_eq!((pos_150.x, pos_150.y), (438, 78));
        assert_eq!((size_150.width, size_150.height), (1542, 1182));
    }

    #[test]
    fn compute_content_rect_from_ratios_matches_rendered_shell_edges() {
        // Matches real screenshot: sidebar right edge at 379 / 1916, toolbar bottom at 67 / 1029
        let ratios = ContentRatios {
            left: 379.0 / 1916.0,
            top: 67.0 / 1029.0,
            width: (1916.0 - 379.0) / 1916.0,
            height: (1029.0 - 67.0) / 1029.0,
        };
        let (pos, size) = compute_content_rect_from_ratios(ratios, 1916, 1029);
        assert_eq!((pos.x, pos.y), (379, 67));
        assert_eq!((size.width, size.height), (1537, 962));
    }

    #[test]
    fn popup_labels_scope_cleanly_per_account_without_prefix_collision() {
        let p1 = next_popup_label("acc_1");
        let p10 = next_popup_label("acc_10");

        assert!(is_popup_for_account(&p1, "acc_1"));
        assert!(!is_popup_for_account(&p10, "acc_1"));
        assert!(is_popup_for_account(&p10, "acc_10"));
        assert!(!is_popup_for_account("slot-acc_1", "acc_1"));
        assert_ne!(next_popup_label("acc_1"), next_popup_label("acc_1"));
    }

    #[test]
    fn resolve_download_destination_uses_configured_dir_and_falls_back_when_invalid() {
        let original = std::env::temp_dir().join("default_dl").join("report:v1?.pdf");
        let custom_dir = std::env::temp_dir().join(format!("mas_dl_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&custom_dir);

        assert_eq!(resolve_download_destination(None, &original), original);
        assert_eq!(
            resolve_download_destination(Some("relative/path"), &original),
            original
        );

        let resolved = resolve_download_destination(custom_dir.to_str(), &original);
        assert_eq!(resolved, custom_dir.join("report_v1_.pdf"));
        assert!(custom_dir.is_dir());

        let _ = std::fs::remove_dir_all(&custom_dir);
    }
}
