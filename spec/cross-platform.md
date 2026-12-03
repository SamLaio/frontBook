# 跨平台設計約定

0.2.0（2026-12-04）以 Rust 核心＋現有瀏覽器取代 Tauri。完整架構與安全邊界見 [瀏覽器架構](browser-runtime.md)。同一份 Rust／TypeScript 原始碼按平台及 CPU 分別建置，不是單一 EXE 跨系統執行。

- 書籍模型、專案、匯入、格式檢查及匯出不引用 Windows API。
- 本機 HTTP、內嵌資源、驗證與 RPC 共用；檔案對話框使用 rfd，開啟瀏覽器使用 webbrowser，平台差異集中在整合層。
- 路徑採 Path／PathBuf，使用系統資料目錄；書內 URL 與檔案系統路徑分開。
- 快捷鍵使用平台慣例，Windows／Linux Ctrl、macOS Command；字型採回退清單，不打包系統字型。
- 安裝包不攜帶瀏覽器引擎。Windows 使用現有 Edge／Chrome／Firefox，macOS 使用 Safari 或其他現有瀏覽器；Linux 使用已安裝瀏覽器及原生檔案選擇服務。
- Windows 0.2.0 優先建置及驗證。Playwright Chromium／WebKit 可做共用介面回歸，但不能代替 macOS／Linux 系統建置、預設瀏覽器啟動、檔案對話框、真實 IME 及桌面環境實測。
- 各系統須另驗證中文／空白路徑、復原、直排、Ruby、選取與復原操作；Linux 包含 X11／Wayland、輸入法框架，macOS 包含 Command 及 Retina。未通過前不宣稱正式支援。
- 不同瀏覽器、字型與閱讀器可能有分頁差異；以內容、結構、語意及操作正確為驗收依據。

0.1.x 的 WKWebView／WebKitGTK／WebView2 建置與實測保留於歷史驗收文件，不能視為新架構的跨平台通過證據。
