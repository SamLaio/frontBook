# 開發、建置與檢查

## 環境與啟動

Windows 實測環境為 Windows 10 19045、Node 24.22.3、npm 10.9.8、Rust MSVC 1.98.0、Java 8。需要 Windows C++ 建置工具、WebView2 Runtime，以及 PATH 上的 java。

Rust 核心位於 src-tauri/src/：book 定義模型與驗證、storage 原子存檔、epub 產生書籍，main 集中系統整合。前端 book-state 管理全書歷程，editor-model／editor-controller 管理 ProseMirror，main 整合介面。確切依賴以兩份 lockfile 為準。EPUBCheck 固定 5.4.0，來源與授權見 [工具說明](../tools/README.md)。

```powershell
npm ci
powershell -NoProfile -ExecutionPolicy Bypass -File tools/setup-epubcheck.ps1
npm run tauri -- dev
```

Vite 綁定 127.0.0.1:5173。單獨 npm run dev 可測介面，但存檔、對話框及匯出需要 Tauri。macOS／Linux 依 [官方先決條件](https://v2.tauri.app/start/prerequisites/) 準備系統套件，再從同份來源建置；Linux 已於 WSL2 Ubuntu 完成原生建置及 Xvfb／WebKitGTK 基本操作，macOS 尚未驗證。

## 檢查命令

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --all-targets
```

Rust 整合測試會真正執行 Java／EPUBCheck。另開終端執行 npm run dev，再測瀏覽器：

```powershell
npx playwright install chromium webkit
npm run test:browser
$env:FRONTBOOK_ENGINE='webkit'
npm run test:browser
Remove-Item Env:FRONTBOOK_ENGINE
node tests/performance.mjs
```

WebKit 測試不能代替 WKWebView／WebKitGTK 原生環境或真實輸入法，合成組字只驗證程式防護。

## Windows 執行檔

先關閉本專案 EXE 避免鎖檔：

```powershell
npm run tauri -- build --debug --no-bundle
npm run test:desktop
npm run tauri -- build --no-bundle
```

產物位於 src-tauri/target/debug/ 或 release/。桌面測試自行啟動 debug EXE，使用獨立暫存資料與隨機 localhost CDP 埠，結束後關閉自身程序。FRONTBOOK_TEST_DATA_DIR 只在 debug 生效，一般啟動不設定診斷變數。

前端已嵌入 EXE。匯出不需要 Java，ZIP 不再附帶 EPUBCheck。開發回歸測試仍以 tools/epubcheck-5.4.0/ 及 Java 驗證產物。WebView2 不隨 ZIP 提供。bundle.active=false，未設定安裝包及簽章。

本機產物統一放 release/<版本>/，EXE、ZIP 與 SHA256 直接放在同層，不增加語言或平台目錄，平台／架構以檔名區分；dist/ 專供 Vite。打包保留第三方授權與使用說明，解壓後核對雜湊。commit、push、tag 與發布須有當前任務授權。測試截圖與資料置於忽略的 test-results/；結果見 [V1 驗證紀錄](v1-validation.md)。

## 官方依據

- [Tauri 命令](https://v2.tauri.app/develop/calling-rust/)、[資源封裝](https://v2.tauri.app/develop/resources/)。
- [ProseMirror 文件](https://prosemirror.net/docs/)。
- [EPUBCheck 5.4.0](https://github.com/w3c/epubcheck/releases/tag/v5.4.0)、[EPUB 3.3](https://www.w3.org/TR/epub-33/)。

本機打包：powershell -NoProfile -ExecutionPolicy Bypass -File tools/package-windows.ps1；完成後執行 node tests/release-smoke.mjs（需先由 fixture 範例生成 test-results/fixture.frontbook）。

## 補充驗收命令

先啟動 Vite，可執行 node tests/ime-history.mjs 與 node tests/editor-acceptance.mjs。Linux 使用 cargo build --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol 建置，再安裝 cargo install tauri-driver --locked 與原生 webkit2gtk-driver、xvfb、xauth，以 FRONTBOOK_LINUX_EXE 指定程式後執行 python3 tests/linux-webdriver.py。實際環境、資料往返及閱讀器結果見 [補充驗收](acceptance-2026-12-02.md)。

Windows 可攜產物預設放 release/<版本>/；例如 release/0.1.0/frontbook.exe。ZIP 解壓後直接包含執行檔、說明及授權，不另包平台資料夾。tests/export-no-java.mjs 會啟動隔離的 Windows EXE 並排除 PATH 中的 Java；需於原生存檔對話框選擇工具輸出的隔離路徑。

## 授權與發布

GitHub Release 每個平台／架構只上傳可攜 ZIP，不上傳 `.sha256`；本機保留校驗檔，發布後以 GitHub 附件的 SHA256 核對。ZIP 根目錄只放 frontbook.exe、操作說明.md、LICENSE 與 third-party-licenses/；原始碼連結併入操作說明，套件清單放在授權資料夾。開發與驗收紀錄留在原始碼。GitHub 自動提供的 Source code 封裝保留。上傳時明確指定 ZIP 路徑，不使用整個目錄或萬用字元。

專案授權為 GPL-3.0-or-later。GitHub 使用 SamLaio/frontBook；首個公開版本為 v0.1.0。發行前完成介面巡查、前端／Rust 檢查與 Windows 原生測試，commit 後才 push 並建立對應 tag 的 release。可攜包包含 LICENSE、對應原始碼連結及第三方授權。

## 0.1.2 匯入與啟動驗收

`cargo test --manifest-path src-tauri/Cargo.toml --all-targets` 涵蓋圖片封面、固定圖片頁、真正固定版面正文拒絕、逐頁覆寫與完整 token 判斷，以及命令列路徑解析。以 Tauri debug 建置後，執行 `node tests/cli-desktop.mjs` 可驗證真實啟動參數、中文／空白路徑、取消及確認匯入、專案開啟與錯誤參數。可用 `FRONTBOOK_CLI_EPUB` 指定本機 EPUB 作隔離驗收；來源檔只讀，不提交書籍內容。
