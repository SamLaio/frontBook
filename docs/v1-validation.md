# 第一版驗證紀錄

日期：2026-12-02，應用程式版本 0.1.0。這是 Windows 功能版的檢查紀錄，尚未通過全部平台及指定輸入法驗收。

## 已通過

- TypeScript 七項模型測試：Ruby 選取／復原／格式保留、罕用字往返、全書歷程、章節刪除與參照防護。
- Rust 六項整合測試：儲存／重開／前一份備份、拒絕未來版本、寫入失敗保留資料、圖片解碼及重複 ID、目錄排除、EPUB 結構／Ruby／雙向註腳。
- 固定 EPUBCheck 5.4.0 實際檢查綜合測試書：0 致命錯誤、0 錯誤、0 警告。
- cargo fmt、Clippy（警告視為錯誤）、TypeScript 與 Vite 建置。
- Playwright Chromium 及 WebKit：多章、排序與刪除復原、Ruby 增改刪、直排、註腳、安全貼上與組字操作防護。組字後殘留 Process／isComposing 旗標的快捷鍵案例已加入回歸測試。
- 原生 Windows WebView2：Rust 生成預覽／XHTML、復原／重做、強制結束後讀回獨立草稿。可攜 release EXE 已另行啟動，內嵌介面及綜合書 Rust 預覽通過；包內 EPUBCheck 檢查桌面匯出成品亦為 0 錯誤／0 警告。
- Windows 原生對話框手動操作：中文路徑存檔、開啟含圖片／Ruby／註腳的多章專案、經 EPUBCheck 檢查後匯出成品。

Chromium 合成單段落效能測量：一萬字插入約 23 ms／復原 24 ms，五萬字約 39 ms／43 ms。這是單次本機操作量測，不是輸入法延遲或最低效能保證。

測試腳本見 tests/；截圖、綜合專案、EPUB 與效能 JSON 位於不提交的 test-results/。

## 本次補充驗收

已核實嘸蝦米／Microsoft 注音，修正長組字復原分裂；完成原生 Linux 建置、WebKitGTK 操作、Windows→Linux→Windows 位元組一致往返，以及 Thorium／SumatraPDF 閱讀檢查。詳細結果與相容性限制見 [補充驗收](acceptance-2026-12-02.md)。

## 尚待驗證

- 已核實及測試嘸蝦米／Microsoft 注音的基本組字、提交與復原，仍待完整詞句及候選重選；倉頡未安裝。
- 跨 Ruby／跨欄選取、方向鍵邊界、DPI、多螢幕與長時間輸入。
- Thorium 閱讀檢查通過；SumatraPDF 導覽及註腳正常，但直排改成橫排並有缺字。Adobe Digital Editions 未穩定呈現，Calibre 啟動遭自動核准審查拒絕。
- macOS 原生建置、WKWebView 及資料往返；Linux 已完成 WSL2 Ubuntu 原生建置與 Xvfb 操作，實際輸入法／Wayland 尚待驗證。
- 安裝包、程式簽章及發布流程。

歷史原型記錄見 [原型驗證](prototype-validation.md)，最新完成狀態見 [TODO](../tasks/todo.md)。

長篇補充：[289,920 字壓力測試](long-book-validation.md)，含分章／單章、資料完整性與實際耗時。
