# 0.1.0 發版驗收 — 2026-12-03

## 介面巡查

Chromium 與 WebKit，900×640、1440×920、1920×1080，搭配白天／書本／黑夜模式，共 192 個案例通過。涵蓋檔案、設定、搜尋、目錄、屬性及匯入對話框，側欄最窄／最寬、長書名、長圖片檔名及來源切換。

移除重複的 H1–H3 快捷鈕、文字設定入口與搜尋返回按鈕；標題保留樣式選單，清單保留工具列按鈕，共用設定保留齒輪入口。長字串換行及書名列省略顯示均通過溢出檢查。

測試：`node tests/interface-audit.mjs`。各功能回歸涵蓋搜尋／取代、段落縮排、表格、目錄、側欄、面板、來源切換、屬性、匯入、未儲存判斷、連結及工作區。

## 模型與建置

- 前端模型測試 27 個通過；TypeScript 檢查與 Vite 建置通過。
- Rust 測試 38 個通過，包含實際 EPUB 匯出及開發用 EPUBCheck 回歸。
- `cargo fmt -- --check` 與 `cargo clippy --all-targets -- -D warnings` 通過。

## Windows 原生

`tests/replace-desktop.mjs` 通過 WebView2 全書取代、一次復原／重做及 Rust 格式檢查。

`tests/desktop.mjs` 通過內嵌介面、Rust 預覽、XHTML／CSS、橫直排、表格、圖片屬性、搜尋跳轉、自動復原寫入及終止後重開恢復。測試使用隔離資料目錄。

正式可攜 EXE 的 `tests/release-smoke.mjs` 通過內嵌介面、CSS／章節來源切換、側欄、目錄、搜尋、配色、Ruby／註腳預覽及格式檢查；未修改使用者書籍或復原資料。ZIP 已逐檔解壓核對 SHA256，並附 GPL、第三方授權及對應原始碼連結。`npm audit --omit=dev` 回報 0 個弱點。

本紀錄不將合成組字當作真實輸入法驗收，也不將瀏覽器 WebKit 當作 macOS 原生驗收。先前平台與長篇書測試另見各驗證文件。
