# Multi-Account Switcher Desktop

跨平台桌面版多帳號切換工具（對應 Android 版 `C:\androidProjects\multi-account-switcher`），目前處於技術選型與架構定案階段。

> **紀錄日期**：2026-12-28

---

## 1. 技術選型結論

- **框架**：**Tauri v2**（Rust 後端 + 系統 WebView）
- **支援平台**：**Windows 10/11**、**macOS 14 (Sonoma)+**
  - **不做 Linux**：移除 WebKitGTK（現代網站相容性、影片編解碼、輸入法表現最弱）這個最大變數。
- **多帳號隔離機制**：
  - **Windows (WebView2 / Chromium)**：每個帳號指定獨立 `data_directory`。
  - **macOS (WKWebView / WebKit)**：使用 `WKWebsiteDataStore(forIdentifier:)`（UUID 隔離），**因此最低版本需限制在 macOS 14+**。
- **為何不選其他方案**：
  - 不選 `CEF`：體積大（150–300MB+）、編譯與 CI 打包成本高、Rust 綁定生態不如 Tauri 成熟。
  - 不選純 Rust GUI（`egui` / `iced`）硬嵌 `wry`：容易卡在彈窗遮擋、縮放、焦點與中文輸入法等跨平台細節。

---

## 2. 功能範圍

### 納入開發（MVP）

- **帳號管理**：CRUD、拖曳排序、即時搜尋、平鋪／按性質／按網站自動分群檢視
- **網址管理**：常用網址清單、預設開啟網址、各帳號專屬起始網址
- **核心隔離與切換**：
  - 各帳號獨立 Profile（Cookie、WebStorage、快取互不干擾）
  - LRU 秒切快取池（上限可調 2–5 個常駐 WebView）
- **桌面排版策略**：
  - 採用 **固定側邊欄 + 頂部工具列**（避開原生 WebView 蓋住浮動 HTML 選單的 airspace 問題）
  - 開啟「設定／下載」等全頁檢視時暫時隱藏當前 WebView
- **基礎瀏覽功能**：上一頁、回起始頁、重整、電腦版／手機版 User-Agent 切換、檔案上傳、檔案下載、圖片貼上
- **下載紀錄**：本機持久化（最多 50 筆，不存原始 URL）＋「開啟資料夾」
- **設定備份**：`.json` 匯出／匯入（與 Android 版雙端互通；僅含帳號名稱、分群、備註、順序、常用網址，不含 Cookie／登入狀態／密碼）
- **自動更新與 CI/CD（$0 路線）**：
  - Public GitHub Releases + `tauri-plugin-updater` / `tauri-plugin-process` + 免費 `minisign` 驗簽
  - Windows：NSIS per-user 安裝版（支援自動更新）＋ 一般免安裝 `.zip`（手動更新）
  - macOS 14+：`aarch64-apple-darwin` ad-hoc 簽章（`.dmg` / `.app.tar.gz`，不付費公證）
- **多語系**：繁體中文／英文

### 明確不做

- Linux 支援
- 生物辨識／裝置鎖（Windows Hello / Touch ID）
- 付費程式碼簽章（Authenticode）與 macOS Apple Developer 公證（Notarization）
- 「用外部瀏覽器開啟」備案
- 電腦版／手機版 User-Agent 切換

---

## 3. 已知風險與 PoC 驗證項目

1. **內嵌 WebView 登入風控**
   - 因決定不做「用外部瀏覽器開啟」備案，PoC 階段務必先拿實際目標網站（特別是有 Google OAuth 或 Meta 體系的服務）在 Windows WebView2 與 macOS WKWebView 各實測一次登入。
2. **多 WebView 行為差異**
   - 確認隱藏非當前 WebView 時的音訊／影片狀態。
   - 確認下載事件、檔案上傳、剪貼簿貼圖能正確對應到觸發的帳號。
3. **隔離邊界**
   - 本機 Profile 隔離**不等於防關聯／防指紋偵測**（IP、螢幕參數、WebGL/Canvas、時區、系統字體仍共用）。
4. **未簽章與公證的限制**
   - 僅適合本機自用或手動放行；未來若要公開分發，需再補 Windows 程式碼簽章與 macOS Apple Developer 簽章／公證。

---

## 4. 目前開發環境狀態（2026-12-28 檢查）

- **Node.js `v24.20.0` / npm `12.2.2`**：已安裝
- **Rust (`rustc` / `cargo` / `rustup`)**：尚未安裝（`C:\Users\User\.cargo\bin` 不存在）
- **Microsoft C++ Build Tools (MSVC)**：待確認／安裝（Windows 編譯 Tauri v2 必備）

---

## 5. 建議開發順序

1. **環境準備**：安裝 `rustup` 與確認 Microsoft C++ Build Tools（MSVC）。
2. **最小 PoC**：建立 Tauri v2 專案，只做「2 個帳號槽位 + 側邊欄切換 + 獨立 `data_directory` / `data_store_identifier` + 隱藏／顯示秒切」，實測目標網站登入與 session 隔離。
3. **搬移純邏輯至 Rust**：對應 Android 版的 `data/` 與 `domain/`（`Account`、排序、自動分群、URL 正規化、下載紀錄上限 50 筆、`.json` 備份 Codec），補上單元測試。
4. **補齊桌面版 UI**：搜尋、三種檢視模式、拖曳排序、工具列、下載頁、設定頁、i18n。

---

## 6. 已確認事項

- [x] 沿用 Android 版現有的 `.json` 備份格式（雙端互通）
- [x] GitHub repo 為 Public（`truedano/multi-account-switcher-desktop`），透過 GitHub Actions `windows-latest` + `macos-latest` matrix 建置發佈
- [x] 不付費簽章／公證；採用免費 `minisign` 驗簽＋macOS ad-hoc 簽章；Windows 採 NSIS 主力（支援自動更新）＋附加一般免安裝 `.zip`
