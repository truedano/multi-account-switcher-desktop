# Multi-Account Switcher Desktop

跨平台桌面版多帳號切換工具（支援 **Windows 10/11**、**macOS 14+**）。每個帳號擁有獨立的瀏覽器 Profile（Cookie、localStorage、IndexedDB 與快取互不干擾），切換帳號免重載，並可與 Android 版透過 `.json` 備份檔雙端互通。

---

## 安裝方式

前往 GitHub [Releases](https://github.com/truedano/multi-account-switcher-desktop/releases/latest) 下載對應檔案：

### Windows 10 / 11
- **安裝版（推薦，支援自動更新）**：下載 `*-setup.exe` 直接執行（預設安裝於使用者目錄，不需要系統管理員權限）。
  - 首次執行若出現 SmartScreen 警告，點「其他資訊」→「仍要執行」。
- **免安裝版（手動更新）**：下載 `*-windows-portable.zip`，解壓縮後直接執行 `multi-account-switcher-desktop.exe`。
  - 若電腦尚未安裝 WebView2 Runtime，請先從 Microsoft 官網安裝。

### macOS 14+（Apple Silicon）
- 下載 `*.dmg`，將 **Multi-Account Switcher** 拖入 `Applications` 資料夾。
- 由於本專案未購買 Apple 開發者簽章與公證，**首次開啟**若被 Gatekeeper 攔截：
  - 方式一：到「系統設定 → 隱私權與安全性」，拉到下方點「仍要打開」。
  - 方式二：在終端機執行一次：
    ```bash
    xattr -cr "/Applications/Multi-Account Switcher.app"
    ```

---

## 基本使用

1. **設定預設網址**：點擊右上角齒輪圖示進入「設定」，加入常用服務網址（例如 `instagram.com`、`threads.net`），並指定其中一個為「預設」。
2. **新增帳號**：點擊左側欄右下角 **`＋`** 按鈕，填入帳號名稱、選填分群、專屬起始網址與備註。
3. **快速切換**：點擊左側帳號卡片即可切換，已快取的帳號會顯示綠色 **`秒切`** 標記（免重載）。
4. **整理帳號**：
   - 頂部可切換 **平鋪／按性質／按網站** 自動分群，或使用右上角放大鏡即時搜尋。
   - 在「平鋪」檢視、未搜尋、選擇「全部」時，按住帳號卡片即可**拖曳調整順序**。
   - 點擊卡片右側 **`⋮`** 可編輯帳號、清除登入資料或刪除槽位。
5. **工具列**：右上角提供上一頁、回起始頁、重新整理、下載紀錄（最多 50 筆，不儲存原始網址，可一鍵開啟系統下載資料夾）與設定。

---

## 備份與還原（與 Android 版互通）

1. 進入「設定 → 備份與還原」。
2. 點擊 **匯出 `.json`** 會開啟系統原生「另存新檔」對話框（可直接存進 Google Drive 桌面版、OneDrive 或 iCloud Drive 資料夾，方便與手機互通）；存檔完成後會顯示實際儲存路徑。
3. 點擊 **匯入 `.json`** 會開啟系統原生檔案選擇視窗，選取桌面版或 Android 版匯出的 `.json` 設定檔即可。
4. 備份檔**僅包含**帳號名稱、分群、備註、排序與常用網址；**不包含** Cookie、登入狀態或密碼，匯入後各帳號需重新登入。

---

## 自動更新

- **Windows 安裝版 / macOS**：進入「設定」，拉到最下方點擊 **「檢查更新」**。
- 有新版本時會顯示更新內容與下載進度條，下載並通過簽章驗證後點擊 **「立即重啟安裝」** 即可。
- Windows 免安裝 `.zip` 版請手動前往 Releases 下載新版覆蓋。

---

## 更新紀錄

### v0.1.2
- 修正新增／編輯帳號等彈窗中，於輸入框拖曳選取文字並拖出視窗外放開時，彈窗會誤關閉的問題。
- 桌面版 Rust library 改為僅輸出 `rlib`，修正 Windows GNU 工具鏈 debug 建置時連結失敗（`export ordinal too large`）的問題。

### v0.1.1
- 備份匯出／匯入改用系統原生檔案對話框，匯出完成後顯示實際儲存路徑。

---

## 注意事項

- 本機 Profile 隔離**不等於防指紋／防關聯**（IP、螢幕參數、字體、時區仍與系統共用）。
- 備註欄位請勿存放明文密碼。
- 技術選型、架構決策與開發細節請見 [ARCHITECTURE.md](ARCHITECTURE.md)。
