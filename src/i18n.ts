export type LanguagePreference = "system" | "zh-hant" | "en";
export type ActiveLocale = "zh-Hant" | "en";

export interface Strings {
  appName: string;
  subtitle: (total: number, warm: number) => string;
  searchPlaceholder: string;
  searchToggle: string;
  addAccount: string;
  editAccount: string;
  deleteAccount: string;
  clearAccount: string;
  downloads: string;
  settings: string;
  back: string;
  cancel: string;
  save: string;
  add: string;
  confirmDelete: string;
  confirmClear: string;
  warmBadge: string;
  urlNotSet: string;
  missingUrlTitle: string;
  missingUrlBody: string;
  groupingFlat: string;
  groupingByGroup: string;
  groupingByService: string;
  filterAll: (count: number) => string;
  ungrouped: string;
  noUrl: string;
  emptyAccountsTitle: string;
  emptyAccountsBody: string;
  selectAccountHint: string;
  selectAccountSub: string;
  toolbarBack: string;
  toolbarHome: string;
  toolbarReload: string;
  dialogNameLabel: string;
  dialogNamePlaceholder: (n: number) => string;
  dialogGroupLabel: string;
  dialogGroupPlaceholder: string;
  dialogUrlLabel: string;
  dialogUrlPlaceholder: string;
  dialogNoteLabel: string;
  dialogNotePlaceholder: string;
  dialogNoteHelper: string;
  deleteConfirmBody: (name: string) => string;
  clearConfirmBody: (name: string) => string;
  downloadsTitle: string;
  downloadsClearFinished: string;
  downloadsRevealFile: string;
  downloadsOpenFile: string;
  downloadsRemoveItem: string;
  downloadsSearchPlaceholder: string;
  downloadsNoMatches: string;
  downloadsToday: string;
  downloadsYesterday: string;
  downloadsEmptyTitle: string;
  downloadsEmptyBody: string;
  downloadsInProgress: string;
  downloadsCompleted: string;
  downloadsFailed: (msg: string) => string;
  settingsTitle: string;
  settingsLanguage: string;
  langSystem: string;
  langZhHant: string;
  langEn: string;
  settingsUrlsTitle: string;
  settingsUrlPlaceholder: string;
  settingsUrlHelper: string;
  settingsAddUrl: string;
  settingsUrlsEmpty: string;
  settingsDefaultBadge: string;
  settingsSetDefault: string;
  settingsPerfTitle: string;
  settingsCacheLimitTitle: string;
  settingsCacheLimitDesc: string;
  settingsBackupTitle: string;
  settingsBackupDesc: string;
  settingsExport: string;
  settingsImport: string;
  settingsBackupConfirmTitle: string;
  settingsBackupConfirmBody: (accounts: number, urls: number) => string;
  settingsBackupConfirmAction: string;
  settingsPrivacyTitle: string;
  settingsPrivacyBody: string[];
  msgAccountAdded: string;
  msgAccountUpdated: string;
  msgAccountDeleted: string;
  msgAccountCleared: string;
  msgUrlAdded: string;
  msgDefaultUrlSet: string;
  msgUrlRemoved: string;
  msgExported: (path: string) => string;
  msgExportFailed: (err: string) => string;
  msgImported: (accounts: number, urls: number) => string;
  msgReused: string;
  msgCreated: string;
  msgMissingUrlForAccount: string;
  msgBackupInvalid: (code: string) => string;
  msgDownloadFileMissing: string;
  dragHint: string;
  updateCheckButton: string;
  updateChecking: string;
  updateAvailableTitle: (ver: string) => string;
  updateCurrentVersion: (ver: string) => string;
  updateNotesLabel: string;
  updateNotesDefault: string;
  updateDownloadNow: string;
  updateLater: string;
  updateDownloadingTitle: string;
  updateDownloadingIndeterminate: string;
  updateReadyTitle: string;
  updateReadyBody: string;
  updateRestartNow: string;
  updateUpToDateTitle: string;
  updateUpToDateBody: (ver: string) => string;
  updateErrorTitle: string;
  updateCheckFailed: (msg: string) => string;
  updateOk: string;
  updateVersionLabel: (ver: string) => string;
}

const ZH_HANT: Strings = {
  appName: "多帳號切換",
  subtitle: (total, warm) => `共 ${total} 個帳號 · 已快取 ${warm} 個`,
  searchPlaceholder: "搜尋名稱、群組、網址或備註",
  searchToggle: "搜尋帳號",
  addAccount: "新增帳號",
  editAccount: "編輯帳號",
  deleteAccount: "刪除帳號槽位",
  clearAccount: "清除登入資料",
  downloads: "下載",
  settings: "設定",
  back: "返回",
  cancel: "取消",
  save: "儲存",
  add: "新增",
  confirmDelete: "確定刪除",
  confirmClear: "確定清除",
  warmBadge: "秒切",
  urlNotSet: "尚未設定起始網址",
  missingUrlTitle: "尚未設定全域起始網址",
  missingUrlBody: "點此或右上角「設定」輸入要登入的服務網址，即可開始使用。",
  groupingFlat: "平鋪",
  groupingByGroup: "按性質",
  groupingByService: "按網站",
  filterAll: (count) => `全部 (${count})`,
  ungrouped: "未分類",
  noUrl: "未設定網址",
  emptyAccountsTitle: "尚無帳號",
  emptyAccountsBody: "點擊右下角「＋」建立第一個獨立 Profile 槽位。",
  selectAccountHint: "請從左側選擇帳號",
  selectAccountSub: "每個帳號使用獨立 WebView Profile（Cookie、localStorage、快取互不干擾），切換免重載。",
  toolbarBack: "上一頁",
  toolbarHome: "回起始頁",
  toolbarReload: "重新整理",
  dialogNameLabel: "帳號名稱",
  dialogNamePlaceholder: (n) => `留空預設為 Account ${n}`,
  dialogGroupLabel: "分群（選填）",
  dialogGroupPlaceholder: "例如 工作、生活、備用",
  dialogUrlLabel: "專屬起始網址（選填）",
  dialogUrlPlaceholder: "留空則使用預設網址",
  dialogNoteLabel: "備註（選填）",
  dialogNotePlaceholder: "例如：綁定信箱、方案到期日或用途",
  dialogNoteHelper: "請勿輸入明文密碼",
  deleteConfirmBody: (name) =>
    `確定要刪除「${name}」這個槽位嗎？\n\n該帳號的 Cookie、本機儲存資料與清單項目都會一併移除，不影響其他帳號。`,
  clearConfirmBody: (name) =>
    `確定要清除「${name}」的所有 Cookie、localStorage、快取與最後網址嗎？\n\n此操作會登出該帳號，且不影響其他帳號。`,
  downloadsTitle: "下載",
  downloadsClearFinished: "清除紀錄",
  downloadsRevealFile: "在資料夾中顯示",
  downloadsOpenFile: "開啟檔案",
  downloadsRemoveItem: "從清單移除",
  downloadsSearchPlaceholder: "搜尋下載紀錄…",
  downloadsNoMatches: "找不到符合的下載紀錄",
  downloadsToday: "今天",
  downloadsYesterday: "昨天",
  downloadsEmptyTitle: "尚無下載項目",
  downloadsEmptyBody: "下載紀錄會顯示在這裡（最多保留 50 筆，不儲存原始 URL）；每次下載時會詢問儲存位置。",
  downloadsInProgress: "下載中…",
  downloadsCompleted: "已完成",
  downloadsFailed: (msg) => `失敗：${msg}`,
  settingsTitle: "設定",
  settingsLanguage: "語言",
  langSystem: "跟隨系統",
  langZhHant: "繁體中文",
  langEn: "English",
  settingsUrlsTitle: "常用服務起始網址",
  settingsUrlPlaceholder: "例如 instagram.com 或 https://example.com",
  settingsUrlHelper: "可儲存多個常用網址並指定其中一個為預設；編輯各帳號時也可直接套用。",
  settingsAddUrl: "加入常用網址",
  settingsUrlsEmpty: "尚未加入任何常用網址。",
  settingsDefaultBadge: "預設",
  settingsSetDefault: "設為預設",
  settingsPerfTitle: "效能與快取",
  settingsCacheLimitTitle: "秒切快取上限",
  settingsCacheLimitDesc: "保留最近使用的 WebView 數量（2–5 個）。記憶體較小時建議 2–3 個。",
  settingsBackupTitle: "備份與還原（與 Android 版雙端互通）",
  settingsBackupDesc:
    "只匯出／匯入帳號名稱、分群、備註、順序與常用網址；明確排除 Cookie、登入狀態與密碼，可安心與 Android 版互相匯入。",
  settingsExport: "匯出 .json",
  settingsImport: "匯入 .json",
  settingsBackupConfirmTitle: "確認匯入設定",
  settingsBackupConfirmBody: (accounts, urls) =>
    `找到 ${accounts} 個帳號與 ${urls} 個常用網址。\n\n匯入將取代目前的帳號清單與常用網址（不含登入狀態）。本機原本各槽位（第 1、第 2…）的登入狀態會留在原位，不會自動清除。確定繼續嗎？`,
  settingsBackupConfirmAction: "取代並匯入",
  settingsPrivacyTitle: "隱私與隔離說明",
  settingsPrivacyBody: [
    "Windows 使用獨立 WebView2 data_directory；macOS 14+ 預留 WKWebsiteDataStore UUID 隔離。",
    "本機 Profile 隔離不等於防關聯或防指紋偵測（IP、螢幕、字體與時區仍共用）。",
    "變更「預設」網址後，未設定專屬網址的帳號會重置最後停留網址。",
    "下載紀錄最多保留 50 筆，且不保存原始下載網址。",
  ],
  msgAccountAdded: "已新增帳號",
  msgAccountUpdated: "已更新帳號設定",
  msgAccountDeleted: "已刪除帳號槽位",
  msgAccountCleared: "已清除該帳號登入資料",
  msgUrlAdded: "已加入常用網址",
  msgDefaultUrlSet: "已設為預設起始網址",
  msgUrlRemoved: "已移除常用網址",
  msgExported: (path) => `已匯出至：${path}`,
  msgExportFailed: (err) => `匯出失敗：${err}`,
  msgImported: (accounts, urls) => `已匯入 ${accounts} 個帳號與 ${urls} 個常用網址`,
  msgReused: "免重載秒切",
  msgCreated: "已建立槽位",
  msgMissingUrlForAccount: "尚未設定此帳號的起始網址，請先至「設定」加入常用網址。",
  msgBackupInvalid: (code) => `備份檔無效：${code}`,
  msgDownloadFileMissing: "找不到該檔案或資料夾（可能已被移動或刪除）",
  dragHint: "平鋪檢視下可拖曳卡片調整順序",
  updateCheckButton: "檢查更新",
  updateChecking: "檢查中…",
  updateAvailableTitle: (ver) => `發現新版本 v${ver}`,
  updateCurrentVersion: (ver) => `當前版本：v${ver}`,
  updateNotesLabel: "更新內容：",
  updateNotesDefault: "新版本已發布，建議更新以獲得最新修正與功能。",
  updateDownloadNow: "立即下載更新",
  updateLater: "稍後再說",
  updateDownloadingTitle: "正在下載更新…",
  updateDownloadingIndeterminate: "下載中…",
  updateReadyTitle: "下載完成",
  updateReadyBody: "更新已下載並通過簽章驗證。點擊「立即重啟安裝」套用新版（macOS 若首次更新被 Gatekeeper 提示，請手動放行一次）。",
  updateRestartNow: "立即重啟安裝",
  updateUpToDateTitle: "目前已是最新版本",
  updateUpToDateBody: (ver) => `當前版本 v${ver}，目前沒有可用的更新。`,
  updateErrorTitle: "提示",
  updateCheckFailed: (msg) => `檢查更新失敗：${msg}`,
  updateOk: "好的",
  updateVersionLabel: (ver) => `版本：v${ver}`,
};

const EN: Strings = {
  appName: "Multi-Account Switcher",
  subtitle: (total, warm) => `${total} accounts · ${warm} cached`,
  searchPlaceholder: "Search name, group, URL, or note",
  searchToggle: "Search accounts",
  addAccount: "Add account",
  editAccount: "Edit account",
  deleteAccount: "Delete account slot",
  clearAccount: "Clear login data",
  downloads: "Downloads",
  settings: "Settings",
  back: "Back",
  cancel: "Cancel",
  save: "Save",
  add: "Add",
  confirmDelete: "Delete",
  confirmClear: "Clear",
  warmBadge: "Instant",
  urlNotSet: "Start URL not set",
  missingUrlTitle: "Global start URL not set",
  missingUrlBody: "Click here or open Settings to add your default service URL.",
  groupingFlat: "Flat",
  groupingByGroup: "By group",
  groupingByService: "By site",
  filterAll: (count) => `All (${count})`,
  ungrouped: "Ungrouped",
  noUrl: "No URL",
  emptyAccountsTitle: "No accounts yet",
  emptyAccountsBody: "Click \"+\" in the bottom-right corner to create your first isolated profile slot.",
  selectAccountHint: "Select an account on the left",
  selectAccountSub: "Each account uses an isolated WebView profile (cookies, localStorage, and cache stay separate).",
  toolbarBack: "Back",
  toolbarHome: "Home",
  toolbarReload: "Reload",
  dialogNameLabel: "Account name",
  dialogNamePlaceholder: (n) => `Leave blank for Account ${n}`,
  dialogGroupLabel: "Group (optional)",
  dialogGroupPlaceholder: "e.g. Work, Personal, Backup",
  dialogUrlLabel: "Custom start URL (optional)",
  dialogUrlPlaceholder: "Leave blank to use default URL",
  dialogNoteLabel: "Note (optional)",
  dialogNotePlaceholder: "e.g. email, renewal date, or purpose",
  dialogNoteHelper: "Do not store plaintext passwords",
  deleteConfirmBody: (name) =>
    `Delete "${name}"?\n\nIts cookies, storage data, and list entry will be removed without affecting other accounts.`,
  clearConfirmBody: (name) =>
    `Clear all cookies, localStorage, cache, and last URL for "${name}"?\n\nThis will sign out the account without affecting other accounts.`,
  downloadsTitle: "Downloads",
  downloadsClearFinished: "Clear history",
  downloadsRevealFile: "Show in folder",
  downloadsOpenFile: "Open file",
  downloadsRemoveItem: "Remove from list",
  downloadsSearchPlaceholder: "Search downloads…",
  downloadsNoMatches: "No matching downloads found",
  downloadsToday: "Today",
  downloadsYesterday: "Yesterday",
  downloadsEmptyTitle: "No downloads yet",
  downloadsEmptyBody: "Download history (up to 50 items, without raw URLs) appears here. You will be asked where to save each download.",
  downloadsInProgress: "Downloading…",
  downloadsCompleted: "Completed",
  downloadsFailed: (msg) => `Failed: ${msg}`,
  settingsTitle: "Settings",
  settingsLanguage: "Language",
  langSystem: "Follow system",
  langZhHant: "繁體中文",
  langEn: "English",
  settingsUrlsTitle: "Saved start URLs",
  settingsUrlPlaceholder: "e.g. instagram.com or https://example.com",
  settingsUrlHelper: "Save multiple URLs and pick one as default. Accounts can also override their own start URL.",
  settingsAddUrl: "Add saved URL",
  settingsUrlsEmpty: "No saved URLs yet.",
  settingsDefaultBadge: "Default",
  settingsSetDefault: "Set default",
  settingsPerfTitle: "Performance & Cache",
  settingsCacheLimitTitle: "Cached slots limit",
  settingsCacheLimitDesc: "Keep 2–5 recently used WebViews resident for instant switching.",
  settingsBackupTitle: "Backup & Restore (Android-compatible)",
  settingsBackupDesc:
    "Exports and imports only account names, groups, notes, order, and saved URLs. Cookies, login states, and passwords are excluded.",
  settingsExport: "Export .json",
  settingsImport: "Import .json",
  settingsBackupConfirmTitle: "Confirm import",
  settingsBackupConfirmBody: (accounts, urls) =>
    `Found ${accounts} accounts and ${urls} saved URLs.\n\nThis replaces your current account list and saved URLs (login sessions are not included). Existing logins stay in their original slots (1st, 2nd, etc.). Continue?`,
  settingsBackupConfirmAction: "Replace & import",
  settingsPrivacyTitle: "Privacy & isolation",
  settingsPrivacyBody: [
    "Windows uses isolated WebView2 data_directory; macOS 14+ reserves WKWebsiteDataStore UUID isolation.",
    "Profile isolation is not anti-fingerprint protection (IP, display, fonts, and timezone remain shared).",
    "Changing the default URL resets last visited URLs for accounts without a custom start URL.",
    "Download history keeps at most 50 entries and never stores raw source URLs.",
  ],
  msgAccountAdded: "Account added",
  msgAccountUpdated: "Account updated",
  msgAccountDeleted: "Account slot deleted",
  msgAccountCleared: "Account login data cleared",
  msgUrlAdded: "Saved URL added",
  msgDefaultUrlSet: "Default start URL updated",
  msgUrlRemoved: "Saved URL removed",
  msgExported: (path) => `Exported to: ${path}`,
  msgExportFailed: (err) => `Export failed: ${err}`,
  msgImported: (accounts, urls) => `Imported ${accounts} accounts and ${urls} saved URLs`,
  msgReused: "Instant switch",
  msgCreated: "Slot created",
  msgMissingUrlForAccount: "Start URL is not set. Add a URL in Settings first.",
  msgBackupInvalid: (code) => `Invalid backup: ${code}`,
  msgDownloadFileMissing: "File or folder not found (it may have been moved or deleted)",
  dragHint: "Drag cards in Flat view to reorder",
  updateCheckButton: "Check for updates",
  updateChecking: "Checking…",
  updateAvailableTitle: (ver) => `New version v${ver} available`,
  updateCurrentVersion: (ver) => `Current version: v${ver}`,
  updateNotesLabel: "Release notes:",
  updateNotesDefault: "A new version is available with the latest fixes and improvements.",
  updateDownloadNow: "Download & update",
  updateLater: "Later",
  updateDownloadingTitle: "Downloading update…",
  updateDownloadingIndeterminate: "Downloading…",
  updateReadyTitle: "Update ready",
  updateReadyBody: "The update has been downloaded and signature-verified. Restart to install it.",
  updateRestartNow: "Restart & install",
  updateUpToDateTitle: "You are up to date",
  updateUpToDateBody: (ver) => `Current version v${ver}. No updates available.`,
  updateErrorTitle: "Notice",
  updateCheckFailed: (msg) => `Update check failed: ${msg}`,
  updateOk: "OK",
  updateVersionLabel: (ver) => `Version: v${ver}`,
};

export function resolveLocale(pref: LanguagePreference): ActiveLocale {
  if (pref === "zh-hant") return "zh-Hant";
  if (pref === "en") return "en";
  return navigator.language.toLowerCase().startsWith("zh") ? "zh-Hant" : "en";
}

export function getStrings(pref: LanguagePreference): Strings {
  return resolveLocale(pref) === "zh-Hant" ? ZH_HANT : EN;
}
