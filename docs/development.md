# 開發、建置與檢查

## 環境與啟動

0.2.0 使用 Rust 本機服務、Axum、rfd 原生對話框及現有瀏覽器，不需要 Tauri、WebView2 或獨立前端伺服器。src-tauri 名稱暫保留；book／storage／epub／epub_import 為共用核心，service 管理命令與檔案交易，server 管理驗證、靜態資源與連線生命週期。

Windows 建置需要 Rust MSVC、C++ 建置工具、Windows SDK 及 Node.js／npm。建置時會將 `src-tauri/icons/icon.ico` 嵌入 `frontbook.exe`，變更圖示後重新執行 Cargo 建置即可。使用者不需要另外放置圖示檔或安裝 Node.js。Windows 本版實測，macOS／Linux 的新啟動層尚待各平台建置與原生對話框實測，不能沿用 0.1.x 的 WebView 驗收結果。

```powershell
npm ci
npm run dev:desktop
npm run build:desktop
powershell -NoProfile -ExecutionPolicy Bypass -File tools/package-windows.ps1
```

前端由 include_dir 嵌入 EXE，修改前端後先執行 npm run build 再編譯 Rust。單獨 npm run dev 只供介面測試，檔案功能需要 Rust 服務。打包版本核對 Cargo.toml 與 package.json；輸出 release/<版本>/，ZIP 解壓總大小超過 100000000 bytes 直接失敗。ZIP 根目錄只含執行檔、操作說明、LICENSE、third-party-licenses/，逐檔解壓核對雜湊。

## 測試

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --all-targets
cargo build --manifest-path src-tauri/Cargo.toml
cargo run --manifest-path src-tauri/Cargo.toml --example fixture -- test-results
cargo run --manifest-path src-tauri/Cargo.toml --example import_fixtures
npx playwright install chromium webkit
npm run test:desktop
```

Rust 的 EPUBCheck 回歸測試另需 Java 與 tools/setup-epubcheck.ps1 下載的工具；實際編輯及匯出完全不依賴 Java。測試資料先以 Cargo examples fixture／import_fixtures 產生，來源以各 example 的參數為準。runtime-flow、runtime-smoke 使用真正的本機服務，分別驗證 Chromium／WebKit 的檔案及編輯往返；runtime-security 驗證金鑰、來源、Host、請求大小、路徑穿越、單分頁與退出；runtime-recovery 驗證異常復原、偏好及離開前儲存。介面回歸另開 npm run dev 後執行 npm run test:browser 及 tests/*-ui.mjs。長篇使用 node tests/runtime-long-book.mjs；正式版原生開啟／另存互動驗收使用 node tests/runtime-native-dialogs.mjs，依輸出的路徑操作，後兩個對話框按取消。驗收結果見 [0.2.0 驗收](browser-runtime-validation.md)。

舊 Tauri／WebView2 CDP 測試保留於 tests/legacy-tauri/ 作歷史參考，不是 0.2.0 驗收入口；原存檔／匯入／格式檢查／CLI／連結／取代案例由 runtime-*、Rust 整合測試及對應 *-ui 測試接手。Playwright 輸入及合成組字不代表真實中文 IME 驗收。

## 程序與資料

正常啟動會開啟預設瀏覽器；--no-browser 改為輸出啟動網址，供自動化使用。網址片段包含暫時驗證金鑰，不可記錄或分享；載入後立即移除片段，重新整理由 sessionStorage 重連。服務只綁定 127.0.0.1 隨機埠，拒絕錯誤 Host／Origin，RPC 必須有金鑰；靜態資源僅能讀取編譯時嵌入的檔案。

一個服務只接受一個 WebSocket 編輯連線；關閉或離開後約 45 秒退出，重新整理可重連。按結束程式依序處理未儲存內容、草稿及偏好後退出。瀏覽器原生離開提醒無法自訂；異常中斷只保證已完成寫入的草稿，重要內容仍需自行儲存。

偏好及 recovery.frontbook 位於系統本機資料目錄 tw.frontbook.prototype/，沿用舊版草稿位置。FRONTBOOK_DATA_DIR 可指定其他資料目錄（含可攜使用）；測試一定隔離資料。FRONTBOOK_TEST_DATA_DIR、FRONTBOOK_TEST_DIALOGS（JSON 路徑／null 佇列）及 FRONTBOOK_TEST_IDLE_SECONDS 僅在 debug 有效；正式版不接受腳本對話框替身。偏好由 Rust 保存，可跨隨機埠及瀏覽器工作階段沿用；舊 WebView 的介面偏好不自動搬移，書籍及復原格式相容。

## 授權與發布

GPL-3.0-or-later；保留原始碼連結與第三方授權。commit、push、tag、release 須有當前任務授權。GitHub 每平台／架構只上傳 ZIP，不上傳 SHA256 獨立附件；本機保留校驗檔，與 GitHub 附件雜湊比對。沒有程式變更時維持版號，實際程式變更須升版。不自行設定簽章或憑證。

## 官方依據

[Axum](https://docs.rs/axum/0.8/axum/)、[rfd](https://docs.rs/rfd/0.18/rfd/)、[webbrowser](https://docs.rs/webbrowser/latest/webbrowser/)、[ProseMirror](https://prosemirror.net/docs/)、[EPUB 3.3](https://www.w3.org/TR/epub-33/)。
