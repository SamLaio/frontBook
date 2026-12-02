# 跨平台設計約定

日期：2026-12-02。使用者要求盡量共用程式碼並能編譯至不同系統。目標為 Windows、macOS、Linux 桌面版，先以 Windows 完成原型，再逐平台建置與驗證；手機平台暫不納入。

## 共用範圍
- 共用 Rust 的書籍模型、資料驗證、專案格式與 EPUB 匯出邏輯；目前的 book／storage／epub 模組不引用 Windows API，維持此邊界。
- 共用 ProseMirror schema、編輯操作與 HTML／CSS，不以使用者代理字串複製三套編輯器。
- Tauri 作為平台整合層，優先使用跨平台 API。必要原生差異集中於平台模組或明確的條件編譯，不散落至書籍模型。
- 檔案路徑使用 Rust Path／PathBuf，不拼接反斜線或寫死磁碟代號；專案內部資源路徑與 EPUB URL 另依各自規則序列化。
- 快捷鍵採平台慣例：Windows／Linux 的 Ctrl、macOS 的 Command；目前編輯器已使用 ProseMirror 的 Mod 綁定，後續選單及測試也需遵循。
- 字型使用可回退的字型清單；不以某個 Windows 專用字型為排版前提。未決定字型授權前，不直接打包系統字型。
- 共用檔案格式需測試中文檔名、Unicode、大小寫、換行及不同系統間搬移；專案可攜性與可執行檔可攜性分開驗證。

## 平台與引擎
| 平台 | Tauri 預設網頁引擎 | 建置及驗證狀態 |
| --- | --- | --- |
| Windows | WebView2 | 已建置 x86_64 debug／release EXE，嘸蝦米／注音基本操作已實測 |
| macOS | WKWebView | 尚未建置、尚未實測；Apple Silicon 優先，Intel 支援依需求確認 |
| Linux | WebKitGTK | 已於 WSL2 Ubuntu 24.04.1 x86_64 建置及 Xvfb／WebKitGTK 操作；真實 IME／Wayland、其他發行版仍待驗證 |

引擎對應來自 [Tauri 程序模型](https://v2.tauri.app/concept/process-model/)，系統建置需求以 [官方先決條件](https://v2.tauri.app/start/prerequisites/)為準。最低系統版本及正式支援架構須於各平台原型通過後記錄，不能僅依框架可編譯就宣稱完整支援。

## 建置原則
共用同一份原始碼，按作業系統與 CPU 架構分別產出程式，不是單一 EXE 可直接在所有系統執行。

先採各平台本機建置：Windows 主機產 Windows 版、macOS 主機產 macOS 版、Linux 主機產 Linux 版。跨編譯可後續評估，不承諾目前 Windows 主機可直接製作所有平台產物。

完成各平台官方先決環境後，原則上沿用 npm ci、npm run tauri -- dev、npm run tauri -- build --debug --no-bundle；這些命令目前僅在 Windows 驗證，macOS／Linux 仍需實際執行。各平台相依及打包形式另外記錄於 docs/development.md。

Windows EXE、macOS .app 及 Linux 執行檔／套件分別處理。macOS universal binary 只代表 macOS 的多 CPU 架構組合，不代表跨作業系統通用。安裝包、簽章與公證留至各平台發版流程訂定，不在目前本機原型階段啟用。

## 驗證原則
- Rust 與 TypeScript 模型測試跨平台執行同一組案例。
- 每個系統都實測本機 Tauri 引擎：中文 IME、游標／選取、直排、Ruby、貼上及復原，不以 Windows 結果代替 WKWebView／WebKitGTK 結果。
- 字型度量與分頁可因引擎及環境不同而有差異；驗收以內容、語意與操作正確為準，另明確記錄影響閱讀的排版差異。
- Linux 另測輸入法框架及 Wayland／X11；macOS 另測 Command 快捷鍵、系統中文輸入法及 Retina 縮放。
- 現有 tests/browser.mjs 預設使用 Edge，tests/desktop.mjs 使用 .exe 與 WebView2 CDP，均屬 Windows 驗證工具；後續拆出共用操作案例及平台啟動介面，不能把這兩支工具宣稱為跨平台端到端測試。
- 同一份專案在不同系統重開後，穩定 ID、章節順序、Ruby 與資源參照一致；匯出 EPUB 的語意與內容一致，不要求 ZIP 時戳等位元組完全相同。

## 現階段執行方式
先保留現有 Tauri＋ProseMirror 原型，避免為跨平台另換引擎。正式書籍功能不得新增不必要的平台依賴。macOS／Linux 建置與實機驗證列入 TODO；沒有對應環境時保留未完成，不偽造通過結果，也不為此建立遠端或 CI 帳號。
