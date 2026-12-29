import "./style.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  accountBadgeColor,
  buildSections,
  compactUrlLabel,
  filterAccounts,
  formatBytes,
  type Account,
  type AccountGroupingMode,
} from "./grouping";
import { getStrings, type LanguagePreference } from "./i18n";

interface AppSettings {
  globalStartUrl: string | null;
  savedStartUrls: string[];
  accounts: Account[];
  maxCachedWebViews: number;
  language: LanguagePreference;
}

type DownloadItemStatus = "IN_PROGRESS" | "COMPLETED" | "FAILED";

interface DownloadRecord {
  id: string;
  filename: string;
  status: DownloadItemStatus;
  bytesDownloaded: number;
  totalBytes: number | null;
  filePath: string | null;
  mimeType: string | null;
  errorMessage: string | null;
  updatedAtMillis: number;
}

interface AppSnapshot {
  settings: AppSettings;
  downloads: DownloadRecord[];
  activeId: string | null;
  warmIds: string[];
  reused: boolean;
  evicted: string[];
}

interface BackupPreview {
  globalStartUrl: string | null;
  savedStartUrlsCount: number;
  accountsCount: number;
}

type PageView = "browser" | "downloads" | "settings";

type ModalState =
  | { kind: "none" }
  | { kind: "add" }
  | { kind: "edit"; account: Account }
  | { kind: "delete"; account: Account }
  | { kind: "clear"; account: Account }
  | { kind: "importConfirm"; rawJson: string; preview: BackupPreview }
  | { kind: "updateAvailable"; version: string; body: string }
  | { kind: "updateDownloading"; percent: number | null }
  | { kind: "updateReady" }
  | { kind: "updateUpToDate"; version: string }
  | { kind: "updateError"; message: string };

let snapshot: AppSnapshot = {
  settings: {
    globalStartUrl: null,
    savedStartUrls: [],
    accounts: [],
    maxCachedWebViews: 3,
    language: "system",
  },
  downloads: [],
  activeId: null,
  warmIds: [],
  reused: false,
  evicted: [],
};

let pageView: PageView = "browser";
let searchExpanded = false;
let searchQuery = "";
let downloadSearchQuery = "";
let hasUnreadDownloads = false;
let hasDownloadErrorBadge = false;
let downloadsBaselineReady = false;
let knownDownloadStates = new Map<string, DownloadItemStatus>();
let groupingMode: AccountGroupingMode = "NONE";
let selectedGroup: string | null = null;
const collapsedSections = new Set<string>();
let modal: ModalState = { kind: "none" };
let modalError: string | null = null;
let settingsUrlInput = "";
let settingsUrlError: string | null = null;
let openMenu: { accountId: string; top: number; right: number } | null = null;
let suppressClickAfterDrag = false;
let toastText: string | null = null;
let toastTimer: number | null = null;
let appVersion = "0.1.2";
let isCheckingUpdate = false;
let pendingUpdate: Update | null = null;

const appEl = document.getElementById("app") as HTMLElement;

function showToast(msg: string, durationMs = 2400): void {
  toastText = msg;
  renderToast();
  if (toastTimer !== null) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toastText = null;
    renderToast();
  }, durationMs);
}

function renderToast(): void {
  const existing = document.getElementById("toast");
  if (!toastText) {
    existing?.remove();
    return;
  }
  const el = existing ?? document.createElement("div");
  el.id = "toast";
  el.className = "toast";
  el.textContent = toastText;
  if (!existing) document.body.appendChild(el);
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

let lastBoundsKey = "";

async function syncContentBounds(): Promise<void> {
  const stage = document.querySelector(".content-stage") as HTMLElement | null;
  if (!stage || window.innerWidth <= 0 || window.innerHeight <= 0) return;
  const rect = stage.getBoundingClientRect();
  const left = rect.left / window.innerWidth;
  const top = rect.top / window.innerHeight;
  const width = rect.width / window.innerWidth;
  const height = rect.height / window.innerHeight;
  const key = `${left.toFixed(5)}:${top.toFixed(5)}:${width.toFixed(5)}:${height.toFixed(5)}`;
  if (key === lastBoundsKey) return;
  lastBoundsKey = key;
  try {
    await invoke("sync_content_bounds", { left, top, width, height });
  } catch {
    // ignore before init
  }
}

async function syncWebviewVisibility(): Promise<void> {
  await syncContentBounds();
  const shouldShow = pageView === "browser" && modal.kind === "none" && snapshot.activeId !== null;
  try {
    await invoke("set_content_visible", { visible: shouldShow });
  } catch {
    // ignore before init
  }
}

function applySnapshot(next: AppSnapshot): void {
  if (!downloadsBaselineReady) {
    downloadsBaselineReady = true;
  } else if (pageView !== "downloads") {
    for (const item of next.downloads) {
      const prev = knownDownloadStates.get(item.id);
      if (prev !== item.status && item.status === "COMPLETED") {
        hasUnreadDownloads = true;
      } else if (prev !== item.status && item.status === "FAILED") {
        hasUnreadDownloads = true;
        hasDownloadErrorBadge = true;
      }
    }
  }
  knownDownloadStates = new Map(next.downloads.map((d) => [d.id, d.status]));
  snapshot = next;
  render();
}

async function refreshState(): Promise<void> {
  const next = await invoke<AppSnapshot>("get_app_state");
  applySnapshot(next);
}

async function handleSwitchAccount(accountId: string): Promise<void> {
  const t = getStrings(snapshot.settings.language);
  openMenu = null;
  pageView = "browser";
  modal = { kind: "none" };
  try {
    await syncContentBounds();
    const next = await invoke<AppSnapshot>("switch_account", { accountId });
    applySnapshot(next);
    showToast(next.reused ? t.msgReused : t.msgCreated);
  } catch (err) {
    const msg = String(err);
    if (msg.includes("MISSING_START_URL")) {
      showToast(t.msgMissingUrlForAccount);
      pageView = "settings";
      render();
      await syncWebviewVisibility();
    } else {
      showToast(msg);
    }
  }
}

async function openPage(next: PageView): Promise<void> {
  openMenu = null;
  pageView = next;
  if (next === "downloads") {
    hasUnreadDownloads = false;
    hasDownloadErrorBadge = false;
  }
  render();
  await syncWebviewVisibility();
}

async function setModal(next: ModalState): Promise<void> {
  openMenu = null;
  modalError = null;
  modal = next;
  render();
  await syncWebviewVisibility();
}

function renderSidebar(): string {
  const t = getStrings(snapshot.settings.language);
  const { settings, warmIds, activeId } = snapshot;
  const warmSet = new Set(warmIds);

  const availableGroups = Array.from(
    new Set(
      settings.accounts
        .map((a) => (a.group ?? "").trim())
        .filter((g) => g.length > 0)
    )
  ).sort();
  if (selectedGroup && !availableGroups.includes(selectedGroup)) {
    selectedGroup = null;
  }

  const filtered = filterAccounts(settings.accounts, searchQuery, groupingMode === "NONE" ? selectedGroup : null);
  const sections = buildSections(filtered, settings.globalStartUrl, groupingMode);
  const canDrag = groupingMode === "NONE" && !searchQuery.trim() && !selectedGroup && settings.accounts.length > 1;

  const missingBanner = !settings.globalStartUrl
    ? `<button type="button" class="banner-missing-url" data-action="go-settings">
         <div class="banner-title">${escapeHtml(t.missingUrlTitle)}</div>
         <div class="banner-body">${escapeHtml(t.missingUrlBody)}</div>
       </button>`
    : "";

  const searchBar = searchExpanded
    ? `<div class="search-wrap">
         <input id="search-input" class="search-input" type="text" placeholder="${escapeHtml(t.searchPlaceholder)}" value="${escapeHtml(searchQuery)}" />
       </div>`
    : "";

  const groupChips =
    groupingMode === "NONE" && availableGroups.length > 0
      ? `<div class="chip-row">
           <button type="button" class="chip ${selectedGroup === null ? "selected-primary" : ""}" data-group-filter="">${escapeHtml(t.filterAll(settings.accounts.length))}</button>
           ${availableGroups
             .map((g) => {
               const count = settings.accounts.filter((a) => (a.group ?? "").trim() === g).length;
               return `<button type="button" class="chip ${selectedGroup === g ? "selected-primary" : ""}" data-group-filter="${escapeHtml(g)}">${escapeHtml(`${g} (${count})`)}</button>`;
             })
             .join("")}
         </div>`
      : "";

  let listHtml = "";
  if (settings.accounts.length === 0) {
    listHtml = `<div class="sidebar-empty">
      <div class="title">${escapeHtml(t.emptyAccountsTitle)}</div>
      <div class="body">${escapeHtml(t.emptyAccountsBody)}</div>
    </div>`;
  } else {
    for (const section of sections) {
      const isCollapsed =
        groupingMode !== "NONE" && !searchQuery.trim() && collapsedSections.has(section.key);
      if (groupingMode !== "NONE") {
        const fallback = groupingMode === "BY_SERVICE" ? t.noUrl : t.ungrouped;
        listHtml += `<button type="button" class="section-header ${isCollapsed ? "collapsed" : ""}" data-toggle-section="${escapeHtml(section.key)}">
          <span class="chevron">▾</span>
          <span class="label">${escapeHtml(section.label ?? fallback)}</span>
          <span class="count">${section.accounts.length}</span>
        </button>`;
      }
      if (isCollapsed) continue;
      for (const acc of section.accounts) {
        const isWarm = warmSet.has(acc.id);
        const isActive = activeId === acc.id && pageView === "browser";
        const effectiveUrl = acc.lastUrl || acc.startUrl || settings.globalStartUrl;
        const urlPart = compactUrlLabel(effectiveUrl, t.urlNotSet);
        const subtitle = acc.group && !selectedGroup ? `${acc.group} · ${urlPart}` : urlPart;
        const initial = acc.displayName.trim().slice(0, 1) || "#";
        const color = accountBadgeColor(acc.id);
        listHtml += `<div class="account-card ${isActive ? "active" : ""}" data-account-id="${escapeHtml(acc.id)}" data-draggable="${canDrag ? "true" : "false"}">
          <div class="avatar-wrap">
            <div class="avatar-circle" style="background:${color}">${escapeHtml(initial)}</div>
            ${isWarm ? `<span class="warm-dot" title="${escapeHtml(t.warmBadge)}"></span>` : ""}
          </div>
          <div class="card-main">
            <div class="card-title-row">
              <span class="card-name">${escapeHtml(acc.displayName)}</span>
              ${isWarm ? `<span class="warm-badge">${escapeHtml(t.warmBadge)}</span>` : ""}
            </div>
            <div class="card-sub">${escapeHtml(subtitle)}</div>
            ${acc.note ? `<div class="card-note">${escapeHtml(acc.note)}</div>` : ""}
          </div>
          <button type="button" class="icon-btn" data-menu-btn="${escapeHtml(acc.id)}" title="⋮">⋮</button>
        </div>`;
      }
    }
    if (canDrag) {
      listHtml += `<div class="drag-hint">${escapeHtml(t.dragHint)}</div>`;
    }
  }

  return `<aside class="sidebar">
    <div class="sidebar-header">
      <div class="title-block">
        <div class="title-row">
          <span class="app-title">${escapeHtml(t.appName)}</span>
          <span class="version-pill">v${escapeHtml(appVersion)}</span>
        </div>
        <div class="subtitle">${escapeHtml(t.subtitle(settings.accounts.length, warmIds.length))}</div>
      </div>
      <button type="button" class="icon-btn ${searchExpanded ? "active" : ""}" data-action="toggle-search" title="${escapeHtml(t.searchToggle)}">${searchExpanded ? "✕" : "⌕"}</button>
    </div>
    ${searchBar}
    ${missingBanner}
    <div class="chip-row">
      <button type="button" class="chip ${groupingMode === "NONE" ? "selected-secondary" : ""}" data-grouping="NONE">${escapeHtml(t.groupingFlat)}</button>
      <button type="button" class="chip ${groupingMode === "BY_GROUP" ? "selected-secondary" : ""}" data-grouping="BY_GROUP">${escapeHtml(t.groupingByGroup)}</button>
      <button type="button" class="chip ${groupingMode === "BY_SERVICE" ? "selected-secondary" : ""}" data-grouping="BY_SERVICE">${escapeHtml(t.groupingByService)}</button>
    </div>
    ${groupChips}
    <div class="account-scroll" id="account-scroll">${listHtml}</div>
    <button type="button" class="sidebar-fab" data-action="open-add" title="${escapeHtml(t.addAccount)}" aria-label="${escapeHtml(t.addAccount)}">＋</button>
  </aside>`;
}

function renderToolbar(): string {
  const t = getStrings(snapshot.settings.language);
  const activeAccount = snapshot.settings.accounts.find((a) => a.id === snapshot.activeId) ?? null;
  const activeDownloads = snapshot.downloads.filter((d) => d.status === "IN_PROGRESS").length;

  const left = activeAccount
    ? `<span class="toolbar-avatar" style="background:${accountBadgeColor(activeAccount.id)}">${escapeHtml(activeAccount.displayName.trim().slice(0, 1) || "#")}</span>
       <span class="toolbar-account-name">${escapeHtml(activeAccount.displayName)}</span>`
    : `<span class="toolbar-account-name">${escapeHtml(t.appName)}</span>`;

  const navButtons =
    activeAccount && pageView === "browser"
      ? `<button type="button" class="icon-btn" data-action="nav-back" title="${escapeHtml(t.toolbarBack)}">←</button>
         <button type="button" class="icon-btn" data-action="nav-home" title="${escapeHtml(t.toolbarHome)}">⌂</button>
         <button type="button" class="icon-btn" data-action="nav-reload" title="${escapeHtml(t.toolbarReload)}">↻</button>`
      : "";

const SETTINGS_ICON_SVG = `<svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor" aria-hidden="true"><path d="M19.14 12.94c.04-.31.06-.63.06-.94 0-.31-.02-.63-.06-.94l2.03-1.58a.5.5 0 0 0 .12-.61l-1.92-3.32a.5.5 0 0 0-.59-.22l-2.39.96a7.02 7.02 0 0 0-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84a.48.48 0 0 0-.48.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96a.5.5 0 0 0-.59.22L2.74 8.87a.47.47 0 0 0 .12.61l2.03 1.58c-.04.31-.06.63-.06.94s.02.63.06.94l-2.03 1.58a.47.47 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.49.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.48-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32a.49.49 0 0 0-.12-.61l-2.03-1.58ZM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2Z"/></svg>`;

  return `<header class="toolbar">
    <div class="toolbar-left">${left}</div>
    <div class="toolbar-right">
      ${navButtons}
      <button type="button" class="icon-btn icon-btn-badged ${pageView === "downloads" ? "active" : ""}" data-action="go-downloads" title="${escapeHtml(t.downloads)}">${activeDownloads > 0 ? activeDownloads : "↓"}${
        activeDownloads > 0
          ? `<span class="toolbar-dot in-progress"></span>`
          : hasUnreadDownloads
            ? `<span class="toolbar-dot ${hasDownloadErrorBadge ? "error" : "done"}"></span>`
            : ""
      }</button>
      <button type="button" class="icon-btn ${pageView === "settings" ? "active" : ""}" data-action="go-settings" title="${escapeHtml(t.settings)}" aria-label="${escapeHtml(t.settings)}">${SETTINGS_ICON_SVG}</button>
    </div>
  </header>`;
}

function downloadFileBadge(filename: string): { label: string; kind: string } {
  const dot = filename.lastIndexOf(".");
  const ext = dot >= 0 && dot < filename.length - 1 ? filename.slice(dot + 1).toLowerCase() : "";
  const label = (ext ? ext.slice(0, 4) : "file").toUpperCase();
  if (ext === "pdf") return { label: "PDF", kind: "pdf" };
  if (["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico"].includes(ext)) {
    return { label, kind: "image" };
  }
  if (["zip", "rar", "7z", "tar", "gz"].includes(ext)) {
    return { label, kind: "archive" };
  }
  if (["mp4", "mkv", "mov", "webm", "avi", "mp3", "wav"].includes(ext)) {
    return { label, kind: "video" };
  }
  if (["doc", "docx", "xls", "xlsx", "ppt", "pptx", "csv", "txt", "md", "json"].includes(ext)) {
    return { label, kind: "doc" };
  }
  return { label, kind: "other" };
}

function parentFolderOf(filePath: string | null): string | null {
  if (!filePath) return null;
  const idx = Math.max(filePath.lastIndexOf("\\"), filePath.lastIndexOf("/"));
  return idx > 0 ? filePath.slice(0, idx) : null;
}

function formatShortTime(millis: number): string {
  if (!millis) return "";
  const d = new Date(millis);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function dateGroupLabel(millis: number, todayLabel: string, yesterdayLabel: string): string {
  const d = new Date(millis || Date.now());
  const now = new Date();
  const startOfDay = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diffDays = Math.round((startOfDay(now) - startOfDay(d)) / 86_400_000);
  if (diffDays === 0) return todayLabel;
  if (diffDays === 1) return yesterdayLabel;
  return `${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()}`;
}

function renderDownloadsPage(): string {
  const t = getStrings(snapshot.settings.language);
  const hasFinished = snapshot.downloads.some((d) => d.status !== "IN_PROGRESS");
  const q = downloadSearchQuery.trim().toLowerCase();
  const filtered = q
    ? snapshot.downloads.filter(
        (d) =>
          d.filename.toLowerCase().includes(q) ||
          (d.filePath ?? "").toLowerCase().includes(q)
      )
    : snapshot.downloads;

  let body: string;
  if (snapshot.downloads.length === 0) {
    body = `<div class="surface-card" style="text-align:center; padding:40px 24px;">
      <div style="font-size:15px; font-weight:600;">${escapeHtml(t.downloadsEmptyTitle)}</div>
      <div class="form-helper" style="font-size:12px;">${escapeHtml(t.downloadsEmptyBody)}</div>
    </div>`;
  } else if (filtered.length === 0) {
    body = `<div class="surface-card" style="text-align:center; padding:28px 24px;">
      <div class="form-helper" style="font-size:13px;">${escapeHtml(t.downloadsNoMatches)}</div>
    </div>`;
  } else {
    const groups: { label: string; items: DownloadRecord[] }[] = [];
    for (const item of filtered) {
      const label = dateGroupLabel(item.updatedAtMillis, t.downloadsToday, t.downloadsYesterday);
      const existing = groups.find((g) => g.label === label);
      if (existing) {
        existing.items.push(item);
      } else {
        groups.push({ label, items: [item] });
      }
    }

    body = groups
      .map((group) => {
        const cards = group.items
          .map((item) => {
            const badge = downloadFileBadge(item.filename);
            const timeText = formatShortTime(item.updatedAtMillis);
            const metaParts: string[] = [];
            if (item.status === "COMPLETED") {
              metaParts.push(t.downloadsCompleted);
              if (item.bytesDownloaded > 0) metaParts.push(formatBytes(item.bytesDownloaded));
            } else if (item.status === "FAILED") {
              metaParts.push(t.downloadsFailed(item.errorMessage ?? "Error"));
            } else {
              metaParts.push(t.downloadsInProgress);
            }
            if (timeText) metaParts.push(timeText);

            const folder = parentFolderOf(item.filePath);
            const nameHtml =
              item.status === "COMPLETED" && item.filePath
                ? `<button type="button" class="download-name-btn" data-open-file="${escapeHtml(item.filePath)}" title="${escapeHtml(t.downloadsOpenFile)}">${escapeHtml(item.filename)}</button>`
                : `<div class="download-name">${escapeHtml(item.filename)}</div>`;

            const revealBtn =
              item.status === "COMPLETED" && item.filePath
                ? `<button type="button" class="icon-btn" data-reveal-file="${escapeHtml(item.filePath)}" title="${escapeHtml(t.downloadsRevealFile)}">
                     <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
                   </button>`
                : "";

            return `<div class="download-card">
              <div class="download-type-badge ${badge.kind}">${escapeHtml(badge.label)}</div>
              <div class="download-card-main">
                ${nameHtml}
                ${folder ? `<div class="download-path" title="${escapeHtml(folder)}">${escapeHtml(folder)}</div>` : ""}
                <div class="download-status ${item.status === "FAILED" ? "failed" : ""}">${escapeHtml(metaParts.join(" · "))}</div>
              </div>
              <div class="download-actions">
                ${revealBtn}
                <button type="button" class="icon-btn danger" data-remove-download="${escapeHtml(item.id)}" title="${escapeHtml(t.downloadsRemoveItem)}">✕</button>
              </div>
            </div>`;
          })
          .join("");
        return `<div class="section-label">${escapeHtml(group.label)}</div><div class="download-group-list">${cards}</div>`;
      })
      .join("");
  }

  const searchHtml =
    snapshot.downloads.length > 0
      ? `<input id="download-search-input" class="search-input" type="text" placeholder="${escapeHtml(t.downloadsSearchPlaceholder)}" value="${escapeHtml(downloadSearchQuery)}" />`
      : "";

  return `<div class="full-page">
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-left">
          <button type="button" class="icon-btn" data-action="back-browser" title="${escapeHtml(t.back)}">←</button>
          <span class="page-title">${escapeHtml(t.downloadsTitle)}</span>
        </div>
        <div class="row-gap">
          ${hasFinished ? `<button type="button" class="btn-text" data-action="clear-finished-downloads">${escapeHtml(t.downloadsClearFinished)}</button>` : ""}
        </div>
      </div>
      ${searchHtml}
      ${body}
    </div>
  </div>`;
}

function renderSettingsPage(): string {
  const t = getStrings(snapshot.settings.language);
  const { settings } = snapshot;

  const urlListHtml =
    settings.savedStartUrls.length === 0
      ? `<div class="form-helper" style="padding:0 4px;">${escapeHtml(t.settingsUrlsEmpty)}</div>`
      : settings.savedStartUrls
          .map((url) => {
            const isDefault = url === settings.globalStartUrl;
            return `<div class="url-item-card">
              <div class="url-item-main">
                <div class="url-item-host">
                  <span>${escapeHtml(compactUrlLabel(url))}</span>
                  ${isDefault ? `<span class="default-badge">${escapeHtml(t.settingsDefaultBadge)}</span>` : ""}
                </div>
                <div class="url-item-full">${escapeHtml(url)}</div>
              </div>
              ${!isDefault ? `<button type="button" class="btn-text" data-set-default-url="${escapeHtml(url)}">${escapeHtml(t.settingsSetDefault)}</button>` : ""}
              <button type="button" class="icon-btn danger" data-remove-url="${escapeHtml(url)}">✕</button>
            </div>`;
          })
          .join("");

  return `<div class="full-page">
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-left">
          <button type="button" class="icon-btn" data-action="back-browser" title="${escapeHtml(t.back)}">←</button>
          <span class="page-title">${escapeHtml(t.settingsTitle)}</span>
        </div>
      </div>

      <div class="section-label">${escapeHtml(t.settingsLanguage)}</div>
      <div class="surface-card">
        <div class="row-gap">
          <button type="button" class="chip ${settings.language === "system" ? "selected-primary" : ""}" data-set-lang="system">${escapeHtml(t.langSystem)}</button>
          <button type="button" class="chip ${settings.language === "zh-hant" ? "selected-primary" : ""}" data-set-lang="zh-hant">${escapeHtml(t.langZhHant)}</button>
          <button type="button" class="chip ${settings.language === "en" ? "selected-primary" : ""}" data-set-lang="en">${escapeHtml(t.langEn)}</button>
        </div>
      </div>

      <div class="section-label">${escapeHtml(t.settingsUrlsTitle)}</div>
      <div class="surface-card">
        <div class="form-field">
          <input id="settings-url-input" class="form-input" type="text" placeholder="${escapeHtml(t.settingsUrlPlaceholder)}" value="${escapeHtml(settingsUrlInput)}" />
          <div class="form-helper">${escapeHtml(t.settingsUrlHelper)}</div>
          ${settingsUrlError ? `<div class="form-error">${escapeHtml(settingsUrlError)}</div>` : ""}
        </div>
        <button type="button" class="btn-primary" data-action="add-saved-url">＋ ${escapeHtml(t.settingsAddUrl)}</button>
      </div>
      ${urlListHtml}

      <div class="section-label">${escapeHtml(t.settingsPerfTitle)}</div>
      <div class="surface-card">
        <div>
          <div style="font-size:13px; font-weight:600;">${escapeHtml(t.settingsCacheLimitTitle)}</div>
          <div class="form-helper" style="margin-top:2px;">${escapeHtml(t.settingsCacheLimitDesc)}</div>
        </div>
        <div class="row-gap">
          ${[2, 3, 4, 5]
            .map(
              (n) =>
                `<button type="button" class="chip ${settings.maxCachedWebViews === n ? "selected-primary" : ""}" data-cache-limit="${n}">${n}</button>`
            )
            .join("")}
        </div>
      </div>

      <div class="section-label">${escapeHtml(t.settingsBackupTitle)}</div>
      <div class="surface-card">
        <div class="form-helper" style="font-size:12px; line-height:1.5;">${escapeHtml(t.settingsBackupDesc)}</div>
        <div class="btn-row-equal">
          <button type="button" class="btn-secondary" data-action="export-backup">${escapeHtml(t.settingsExport)}</button>
          <button type="button" class="btn-primary" data-action="import-backup">${escapeHtml(t.settingsImport)}</button>
        </div>
      </div>

      <div class="privacy-card">
        <div style="font-size:13px; font-weight:600;">${escapeHtml(t.settingsPrivacyTitle)}</div>
        <ul>${t.settingsPrivacyBody.map((line) => `<li>${escapeHtml(line)}</li>`).join("")}</ul>
        <div class="version-meta">${escapeHtml(t.updateVersionLabel(appVersion))}</div>
      </div>
      <button type="button" class="btn-secondary" data-action="check-update" ${isCheckingUpdate ? "disabled" : ""}>${escapeHtml(isCheckingUpdate ? t.updateChecking : t.updateCheckButton)}</button>
    </div>
  </div>`;
}

function renderModal(): string {
  if (modal.kind === "none") return "";
  const t = getStrings(snapshot.settings.language);

  if (modal.kind === "add" || modal.kind === "edit") {
    const isEdit = modal.kind === "edit";
    const acc = modal.kind === "edit" ? modal.account : null;
    const urlChips =
      snapshot.settings.savedStartUrls.length > 0
        ? `<div class="row-gap">
             ${snapshot.settings.savedStartUrls
               .map(
                 (u) =>
                   `<button type="button" class="chip" data-fill-url="${escapeHtml(u)}">${escapeHtml(compactUrlLabel(u))}</button>`
               )
               .join("")}
           </div>`
        : "";
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(isEdit ? t.editAccount : t.addAccount)}</div>
        <div class="form-field">
          <label>${escapeHtml(t.dialogNameLabel)}</label>
          <input id="modal-name" class="form-input" type="text" placeholder="${escapeHtml(t.dialogNamePlaceholder(snapshot.settings.accounts.length + 1))}" value="${escapeHtml(acc?.displayName ?? "")}" />
        </div>
        <div class="form-field">
          <label>${escapeHtml(t.dialogGroupLabel)}</label>
          <input id="modal-group" class="form-input" type="text" placeholder="${escapeHtml(t.dialogGroupPlaceholder)}" value="${escapeHtml(acc?.group ?? "")}" />
        </div>
        <div class="form-field">
          <label>${escapeHtml(t.dialogUrlLabel)}</label>
          <input id="modal-url" class="form-input" type="text" placeholder="${escapeHtml(t.dialogUrlPlaceholder)}" value="${escapeHtml(acc?.startUrl ?? "")}" />
          ${urlChips}
        </div>
        <div class="form-field">
          <label>${escapeHtml(t.dialogNoteLabel)}</label>
          <input id="modal-note" class="form-input" type="text" placeholder="${escapeHtml(t.dialogNotePlaceholder)}" value="${escapeHtml(acc?.note ?? "")}" />
          <div class="form-helper">${escapeHtml(t.dialogNoteHelper)}</div>
        </div>
        ${modalError ? `<div class="form-error">${escapeHtml(modalError)}</div>` : ""}
        <div class="modal-actions">
          <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.cancel)}</button>
          <button type="button" class="btn-primary" data-action="submit-account-modal">${escapeHtml(isEdit ? t.save : t.add)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "delete") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.deleteAccount)}</div>
        <div class="modal-body">${escapeHtml(t.deleteConfirmBody(modal.account.displayName))}</div>
        <div class="modal-actions">
          <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.cancel)}</button>
          <button type="button" class="btn-danger" data-action="confirm-delete">${escapeHtml(t.confirmDelete)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "clear") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.clearAccount)}</div>
        <div class="modal-body">${escapeHtml(t.clearConfirmBody(modal.account.displayName))}</div>
        <div class="modal-actions">
          <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.cancel)}</button>
          <button type="button" class="btn-danger" data-action="confirm-clear">${escapeHtml(t.confirmClear)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "updateAvailable") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.updateAvailableTitle(modal.version))}</div>
        <div class="form-helper">${escapeHtml(t.updateCurrentVersion(appVersion))}</div>
        <div style="font-size:12px; font-weight:600;">${escapeHtml(t.updateNotesLabel)}</div>
        <div class="release-notes-box">${escapeHtml(modal.body || t.updateNotesDefault)}</div>
        <div class="modal-actions">
          <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.updateLater)}</button>
          <button type="button" class="btn-primary" data-action="download-update">${escapeHtml(t.updateDownloadNow)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "updateDownloading") {
    const pct = modal.percent;
    const width = pct !== null ? `${pct}%` : "35%";
    const label = pct !== null ? `${pct}%` : t.updateDownloadingIndeterminate;
    return `<div class="modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.updateDownloadingTitle)}</div>
        <div class="progress-track"><div class="progress-fill" style="width:${width}"></div></div>
        <div class="form-helper" style="text-align:center;">${escapeHtml(label)}</div>
      </div>
    </div>`;
  }

  if (modal.kind === "updateReady") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.updateReadyTitle)}</div>
        <div class="modal-body">${escapeHtml(t.updateReadyBody)}</div>
        <div class="modal-actions">
          <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.cancel)}</button>
          <button type="button" class="btn-primary" data-action="relaunch-update">${escapeHtml(t.updateRestartNow)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "updateUpToDate") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.updateUpToDateTitle)}</div>
        <div class="modal-body">${escapeHtml(t.updateUpToDateBody(modal.version))}</div>
        <div class="modal-actions">
          <button type="button" class="btn-primary" data-action="close-modal">${escapeHtml(t.updateOk)}</button>
        </div>
      </div>
    </div>`;
  }

  if (modal.kind === "updateError") {
    return `<div class="modal-backdrop" data-action="close-modal-backdrop">
      <div class="modal-card">
        <div class="modal-title">${escapeHtml(t.updateErrorTitle)}</div>
        <div class="modal-body">${escapeHtml(modal.message)}</div>
        <div class="modal-actions">
          <button type="button" class="btn-primary" data-action="close-modal">${escapeHtml(t.updateOk)}</button>
        </div>
      </div>
    </div>`;
  }

  return `<div class="modal-backdrop" data-action="close-modal-backdrop">
    <div class="modal-card">
      <div class="modal-title">${escapeHtml(t.settingsBackupConfirmTitle)}</div>
      <div class="modal-body">${escapeHtml(t.settingsBackupConfirmBody(modal.preview.accountsCount, modal.preview.savedStartUrlsCount))}</div>
      <div class="modal-actions">
        <button type="button" class="btn-text" data-action="close-modal">${escapeHtml(t.cancel)}</button>
        <button type="button" class="btn-primary" data-action="confirm-import">${escapeHtml(t.settingsBackupConfirmAction)}</button>
      </div>
    </div>
  </div>`;
}

function renderContextMenu(): string {
  if (!openMenu) return "";
  const t = getStrings(snapshot.settings.language);
  const top = Math.max(8, Math.min(openMenu.top, window.innerHeight - 138));
  const sidebarEl = document.querySelector(".sidebar") as HTMLElement | null;
  const sidebarWidth = sidebarEl ? sidebarEl.getBoundingClientRect().right : 292;
  const rightOffset = Math.max(8, sidebarWidth - openMenu.right);
  return `<div class="account-menu" style="top:${top}px; right:${Math.max(8, window.innerWidth - sidebarWidth + rightOffset)}px;" data-menu-panel="true">
    <button type="button" class="menu-item" data-menu-action="edit" data-account-id="${escapeHtml(openMenu.accountId)}">${escapeHtml(t.editAccount)}</button>
    <button type="button" class="menu-item" data-menu-action="clear" data-account-id="${escapeHtml(openMenu.accountId)}">${escapeHtml(t.clearAccount)}</button>
    <button type="button" class="menu-item danger" data-menu-action="delete" data-account-id="${escapeHtml(openMenu.accountId)}">${escapeHtml(t.deleteAccount)}</button>
  </div>`;
}

function render(): void {
  const t = getStrings(snapshot.settings.language);
  let stageHtml = "";
  if (pageView === "downloads") {
    stageHtml = renderDownloadsPage();
  } else if (pageView === "settings") {
    stageHtml = renderSettingsPage();
  } else if (!snapshot.activeId) {
    stageHtml = `<div class="empty-stage">
      <h2>${escapeHtml(t.selectAccountHint)}</h2>
      <p>${escapeHtml(t.selectAccountSub)}</p>
    </div>`;
  }

  appEl.innerHTML = `
    ${renderSidebar()}
    <main class="main-pane">
      ${renderToolbar()}
      <div class="content-stage">${stageHtml}</div>
    </main>
    ${renderContextMenu()}
    ${renderModal()}
  `;
  bindEvents();
  renderToast();
  requestAnimationFrame(() => {
    void syncContentBounds();
  });
}

function bindEvents(): void {
  const t = getStrings(snapshot.settings.language);

  const searchInput = document.getElementById("search-input") as HTMLInputElement | null;
  if (searchInput) {
    searchInput.addEventListener("input", () => {
      searchQuery = searchInput.value;
      const caret = searchInput.selectionStart ?? searchQuery.length;
      render();
      const restored = document.getElementById("search-input") as HTMLInputElement | null;
      if (restored) {
        restored.focus();
        restored.setSelectionRange(caret, caret);
      }
    });
  }

  const downloadSearchInput = document.getElementById("download-search-input") as HTMLInputElement | null;
  if (downloadSearchInput) {
    downloadSearchInput.addEventListener("input", () => {
      downloadSearchQuery = downloadSearchInput.value;
      const caret = downloadSearchInput.selectionStart ?? downloadSearchQuery.length;
      render();
      const restored = document.getElementById("download-search-input") as HTMLInputElement | null;
      if (restored) {
        restored.focus();
        restored.setSelectionRange(caret, caret);
      }
    });
  }

  const settingsUrlEl = document.getElementById("settings-url-input") as HTMLInputElement | null;
  if (settingsUrlEl) {
    settingsUrlEl.addEventListener("input", () => {
      settingsUrlInput = settingsUrlEl.value;
      settingsUrlError = null;
    });
  }

  appEl.querySelectorAll<HTMLElement>("[data-account-id].account-card").forEach((card) => {
    const id = card.dataset.accountId!;
    card.addEventListener("click", (e) => {
      if ((e.target as HTMLElement).closest("[data-menu-btn]")) return;
      if (suppressClickAfterDrag) {
        suppressClickAfterDrag = false;
        return;
      }
      void handleSwitchAccount(id);
    });

    if (card.dataset.draggable !== "true") return;

    card.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || (e.target as HTMLElement).closest("[data-menu-btn]")) return;
      const startY = e.clientY;
      let started = false;
      let targetId: string | null = null;
      let insertAfter = false;

      const clearIndicators = () => {
        appEl.querySelectorAll(".account-card").forEach((c) => {
          c.classList.remove("drag-over-top", "drag-over-bottom");
        });
      };

      const onMove = (ev: PointerEvent) => {
        const dy = ev.clientY - startY;
        if (!started) {
          if (Math.abs(dy) < 6) return;
          started = true;
          card.classList.add("dragging");
          document.body.classList.add("is-dragging");
          try {
            card.setPointerCapture(e.pointerId);
          } catch {
            // ignore capture errors
          }
        }
        ev.preventDefault();
        card.style.transform = `translateY(${dy}px) scale(1.02)`;

        clearIndicators();
        targetId = null;
        const others = Array.from(
          appEl.querySelectorAll<HTMLElement>("[data-account-id].account-card")
        ).filter((el) => el !== card);
        for (const other of others) {
          const rect = other.getBoundingClientRect();
          if (ev.clientY >= rect.top && ev.clientY <= rect.bottom) {
            targetId = other.dataset.accountId ?? null;
            insertAfter = ev.clientY > rect.top + rect.height / 2;
            other.classList.add(insertAfter ? "drag-over-bottom" : "drag-over-top");
            break;
          }
        }
      };

      const onFinish = () => {
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onFinish);
        window.removeEventListener("pointercancel", onFinish);
        clearIndicators();
        card.classList.remove("dragging");
        card.style.transform = "";
        document.body.classList.remove("is-dragging");

        if (!started) return;
        suppressClickAfterDrag = true;
        window.setTimeout(() => {
          suppressClickAfterDrag = false;
        }, 0);

        if (!targetId || targetId === id) return;
        const ids = snapshot.settings.accounts.map((a) => a.id);
        const from = ids.indexOf(id);
        const targetIndex = ids.indexOf(targetId);
        if (from < 0 || targetIndex < 0) return;
        const [moved] = ids.splice(from, 1);
        const adjustedTarget = ids.indexOf(targetId);
        const dest = insertAfter ? adjustedTarget + 1 : adjustedTarget;
        ids.splice(dest, 0, moved);
        void invoke<AppSnapshot>("reorder_accounts", { orderedIds: ids }).then(applySnapshot);
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onFinish);
      window.addEventListener("pointercancel", onFinish);
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-menu-btn]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const rect = btn.getBoundingClientRect();
      const id = btn.dataset.menuBtn!;
      openMenu = openMenu?.accountId === id ? null : { accountId: id, top: rect.bottom + 4, right: rect.right };
      render();
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-menu-action]").forEach((item) => {
    item.addEventListener("click", () => {
      const action = item.dataset.menuAction!;
      const id = item.dataset.accountId!;
      const account = snapshot.settings.accounts.find((a) => a.id === id);
      if (!account) return;
      if (action === "edit") void setModal({ kind: "edit", account });
      if (action === "clear") void setModal({ kind: "clear", account });
      if (action === "delete") void setModal({ kind: "delete", account });
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-grouping]").forEach((btn) => {
    btn.addEventListener("click", () => {
      groupingMode = btn.dataset.grouping as AccountGroupingMode;
      if (groupingMode !== "NONE") selectedGroup = null;
      render();
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-group-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const val = btn.dataset.groupFilter ?? "";
      selectedGroup = val || null;
      render();
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-toggle-section]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const key = btn.dataset.toggleSection!;
      if (collapsedSections.has(key)) collapsedSections.delete(key);
      else collapsedSections.add(key);
      render();
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-set-lang]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const language = btn.dataset.setLang as LanguagePreference;
      void invoke<AppSnapshot>("set_language", { language }).then(applySnapshot);
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-open-file]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const filePath = btn.dataset.openFile!;
      void invoke("open_download_file", { filePath }).catch((err) => {
        showToast(String(err) === "FILE_NOT_FOUND" ? t.msgDownloadFileMissing : String(err));
      });
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-remove-download]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.removeDownload!;
      void invoke<AppSnapshot>("remove_download_record", { id }).then(applySnapshot);
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-reveal-file]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const filePath = btn.dataset.revealFile!;
      void invoke("reveal_download_file", { filePath }).catch((err) => {
        showToast(String(err) === "FILE_NOT_FOUND" ? t.msgDownloadFileMissing : String(err));
      });
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-set-default-url]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const url = btn.dataset.setDefaultUrl!;
      void invoke<AppSnapshot>("set_global_start_url", { url }).then((next) => {
        applySnapshot(next);
        showToast(t.msgDefaultUrlSet);
      });
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-remove-url]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const url = btn.dataset.removeUrl!;
      void invoke<AppSnapshot>("remove_saved_url", { url }).then((next) => {
        applySnapshot(next);
        showToast(t.msgUrlRemoved);
      });
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-cache-limit]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const limit = Number.parseInt(btn.dataset.cacheLimit!, 10);
      void invoke<AppSnapshot>("set_max_cached_webviews", { limit }).then(applySnapshot);
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-fill-url]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const input = document.getElementById("modal-url") as HTMLInputElement | null;
      if (input) input.value = btn.dataset.fillUrl!;
    });
  });

  appEl.querySelectorAll<HTMLElement>("[data-action]").forEach((el) => {
    let mouseDownOnSelf = false;
    if (el.dataset.action === "close-modal-backdrop") {
      el.addEventListener("mousedown", (e) => {
        mouseDownOnSelf = e.target === el;
      });
    }
    el.addEventListener("click", (e) => {
      const action = el.dataset.action!;
      if (action === "close-modal-backdrop") {
        const shouldClose = mouseDownOnSelf && e.target === el;
        mouseDownOnSelf = false;
        if (!shouldClose) return;
      }
      switch (action) {
        case "toggle-search":
          searchExpanded = !searchExpanded;
          if (!searchExpanded) searchQuery = "";
          render();
          if (searchExpanded) (document.getElementById("search-input") as HTMLInputElement | null)?.focus();
          break;
        case "open-add":
          void setModal({ kind: "add" });
          break;
        case "go-downloads":
          void openPage("downloads");
          break;
        case "go-settings":
          void openPage("settings");
          break;
        case "back-browser":
          void openPage("browser");
          break;
        case "nav-back":
          void invoke("nav_back");
          break;
        case "nav-home":
          void invoke("nav_home");
          break;
        case "nav-reload":
          void invoke("nav_reload");
          break;
        case "clear-finished-downloads":
          void invoke<AppSnapshot>("clear_finished_downloads").then(applySnapshot);
          break;
        case "add-saved-url":
          void invoke<AppSnapshot>("add_saved_url", { url: settingsUrlInput })
            .then((next) => {
              settingsUrlInput = "";
              settingsUrlError = null;
              applySnapshot(next);
              showToast(t.msgUrlAdded);
            })
            .catch((err) => {
              settingsUrlError = String(err);
              render();
            });
          break;
        case "export-backup":
          void handleExportBackup();
          break;
        case "import-backup":
          void handleImportBackup();
          break;
        case "close-modal":
        case "close-modal-backdrop":
          void setModal({ kind: "none" });
          break;
        case "submit-account-modal": {
          const name = (document.getElementById("modal-name") as HTMLInputElement)?.value ?? "";
          const group = (document.getElementById("modal-group") as HTMLInputElement)?.value ?? "";
          const url = (document.getElementById("modal-url") as HTMLInputElement)?.value ?? "";
          const note = (document.getElementById("modal-note") as HTMLInputElement)?.value ?? "";
          if (modal.kind === "add") {
            void invoke<AppSnapshot>("add_account", {
              name: name.trim() || null,
              startUrl: url.trim() || null,
              group: group.trim() || null,
              note: note.trim() || null,
            })
              .then((next) => {
                applySnapshot(next);
                showToast(t.msgAccountAdded);
                void setModal({ kind: "none" });
              })
              .catch((err) => {
                modalError = String(err);
                render();
              });
          } else if (modal.kind === "edit") {
            void invoke<AppSnapshot>("update_account", {
              accountId: modal.account.id,
              displayName: name,
              startUrl: url.trim() || null,
              group: group.trim() || null,
              note: note.trim() || null,
            })
              .then((next) => {
                applySnapshot(next);
                showToast(t.msgAccountUpdated);
                void setModal({ kind: "none" });
              })
              .catch((err) => {
                modalError = String(err);
                render();
              });
          }
          break;
        }
        case "confirm-delete":
          if (modal.kind === "delete") {
            const id = modal.account.id;
            void invoke<AppSnapshot>("delete_account", { accountId: id }).then((next) => {
              applySnapshot(next);
              showToast(t.msgAccountDeleted);
              void setModal({ kind: "none" });
            });
          }
          break;
        case "confirm-clear":
          if (modal.kind === "clear") {
            const id = modal.account.id;
            void invoke<AppSnapshot>("clear_account_data", { accountId: id }).then((next) => {
              applySnapshot(next);
              showToast(t.msgAccountCleared);
              void setModal({ kind: "none" });
            });
          }
          break;
        case "confirm-import":
          if (modal.kind === "importConfirm") {
            const { rawJson, preview } = modal;
            void invoke<AppSnapshot>("apply_backup_json", { rawJson })
              .then((next) => {
                applySnapshot(next);
                showToast(t.msgImported(preview.accountsCount, preview.savedStartUrlsCount));
                void setModal({ kind: "none" });
              })
              .catch((err) => showToast(String(err)));
          }
          break;
        case "check-update":
          void handleCheckForUpdates();
          break;
        case "download-update":
          void handleDownloadUpdate();
          break;
        case "relaunch-update":
          void relaunch();
          break;
      }
    });
  });
}

document.addEventListener("click", (e) => {
  if (openMenu && !(e.target as HTMLElement).closest("[data-menu-panel], [data-menu-btn]")) {
    openMenu = null;
    render();
  }
});

window.addEventListener("resize", () => {
  lastBoundsKey = "";
  void syncContentBounds();
});

void listen("downloads-updated", () => {
  void refreshState();
});

async function handleExportBackup(): Promise<void> {
  const t = getStrings(snapshot.settings.language);
  const date = new Date().toISOString().slice(0, 10).replace(/-/g, "");
  try {
    const destPath = await save({
      defaultPath: `multi-account-settings-${date}.json`,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!destPath) return;
    const contents = await invoke<string>("export_backup_json");
    const savedPath = await invoke<string>("write_backup_file", {
      path: destPath,
      contents,
    });
    showToast(t.msgExported(savedPath), 4500);
  } catch (err) {
    showToast(t.msgExportFailed(String(err)));
  }
}

async function handleImportBackup(): Promise<void> {
  const t = getStrings(snapshot.settings.language);
  try {
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!selected || typeof selected !== "string") return;
    const rawJson = await invoke<string>("read_backup_file", { path: selected });
    const preview = await invoke<BackupPreview>("preview_backup_json", { rawJson });
    await setModal({ kind: "importConfirm", rawJson, preview });
  } catch (err) {
    showToast(t.msgBackupInvalid(String(err)));
  }
}

async function handleCheckForUpdates(): Promise<void> {
  if (isCheckingUpdate) return;
  const t = getStrings(snapshot.settings.language);
  isCheckingUpdate = true;
  render();
  try {
    const update = await check();
    if (update) {
      pendingUpdate = update;
      await setModal({
        kind: "updateAvailable",
        version: update.version,
        body: update.body ?? "",
      });
    } else {
      pendingUpdate = null;
      await setModal({ kind: "updateUpToDate", version: appVersion });
    }
  } catch (err) {
    await setModal({
      kind: "updateError",
      message: t.updateCheckFailed(String(err)),
    });
  } finally {
    isCheckingUpdate = false;
    render();
  }
}

async function handleDownloadUpdate(): Promise<void> {
  if (!pendingUpdate) return;
  const t = getStrings(snapshot.settings.language);
  let totalBytes = 0;
  let downloaded = 0;
  await setModal({ kind: "updateDownloading", percent: null });
  try {
    await pendingUpdate.downloadAndInstall((event) => {
      if (event.event === "Started") {
        totalBytes = event.data.contentLength ?? 0;
        downloaded = 0;
        modal = { kind: "updateDownloading", percent: totalBytes > 0 ? 0 : null };
        render();
      } else if (event.event === "Progress") {
        downloaded += event.data.chunkLength;
        const percent =
          totalBytes > 0 ? Math.min(100, Math.round((downloaded * 100) / totalBytes)) : null;
        modal = { kind: "updateDownloading", percent };
        render();
      } else if (event.event === "Finished") {
        modal = { kind: "updateReady" };
        render();
      }
    });
    modal = { kind: "updateReady" };
    render();
  } catch (err) {
    await setModal({
      kind: "updateError",
      message: t.updateCheckFailed(String(err)),
    });
  }
}

void getVersion()
  .then((v) => {
    appVersion = v;
    render();
  })
  .catch(() => {});

void refreshState();
