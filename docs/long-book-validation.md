# 二十萬字以上 EPUB 壓力測試

日期：2026-12-02；frontBook 0.1.0，含配色模式的最新前端。Windows 原生 WebView2 debug EXE，前端為正式 Vite 建置；CPU 為 Intel i5-11400。Rust 檔案效能另以 release 範例測量。

## 測試書

《山海長途：二十萬字壓力測試書》為可重現的合成資料，正文段落含 **289,920 個基本漢字**，不把標點、數字、標題及註腳計入此數字。共 24 章、1,920 段，另含 Ruby、直排內橫排、註腳、跨章連結、罕用字及 emoji。

另把全部內容合併成單一章節，保留標題及穩定 ID，調整跨章連結為章內連結，測試極端長章。內容由數個測試段落模板重複組成，不是完整原創小說。

獨立解包計數得到 XHTML 漢字 291,144 個（含標題、註腳等），24 個章節檔。未壓縮 EPUB 約 1.06 MB；因測試文字重複率高，ZIP 僅約 57 KB，不可用這個壓縮大小推估一般小說的檔案大小。專案 JSON 約 1.56 MB。

## 資料及格式結果

- Rust 正式存檔→讀回模型逐項一致；release 存檔 41 ms、讀回 21 ms、EPUB 產生 22 ms，不包含 Java 啟動及 EPUBCheck 耗時。
- 原始分章書、原始單章書、桌面編輯後的分章書與單章書均通過 EPUBCheck 5.4.0：0 致命錯誤、0 錯誤、0 警告。
- 解包核對 mimetype 第一項、不壓縮，章節數與中文字數符合條件。
- 桌面使用獨立草稿及 WebView 設定目錄，實際經 Rust 復原入口載入。驗證插字、復原、重做、橫直排、閱讀預覽、唯讀 XHTML、最後章節切換及自動復原存檔。
- 讀回桌面存下的草稿，比對第一章預期文字及所有未修改章節，內容一致；再透過 Rust 正式存檔、重開及匯出通過驗證。
- 兩種情境皆未觀察到程式當機、JavaScript 錯誤或內容遺失。
- Thorium 3.5.1（Ubuntu／Xvfb）實際開啟分章 EPUB，第一章閱讀、24 章目錄與跳到最後一章通過，保留截圖。

## 桌面操作耗時

每項為一次本機操作，包含自動化呼叫及畫面更新，並非最低效能保證。

| 操作 | 24 章 | 全書單章 |
| --- | ---: | ---: |
| 程式啟動至復原內容可見 | 1,184 ms | 1,093 ms |
| 插入八個中文字 | 45 ms | 49 ms |
| 復原 | 57 ms | 78 ms |
| 重做 | 63 ms | 76 ms |
| 切換直排 | 84 ms | 300 ms |
| 產生並顯示閱讀預覽 | 405 ms | 1,175 ms |
| 切換至 XHTML | 310 ms | 151 ms |
| 切到最後一章 | 79 ms | 不適用 |

主要差異是全書單章的直排與預覽：仍能操作，但預覽約需 1.2 秒，有可察覺的等待。長篇建議按章節拆分。JavaScript heap 觀測值約 8–13 MB，這不是整個 WebView2 的程序記憶體，也不是長時間洩漏測試。

本次未測多小時連續編輯、二十萬字真實 IME 連續輸入或大量高解析圖片；不以單次測試宣稱這些項目通過。

## 產物與重跑

- 可供使用者開啟的 EPUB 與專案：`artifacts/books/山海長途-二十八萬字測試.epub`、同名 `.frontbook`。
- 原始資料、單章變體、編輯後專案／EPUB、計數、JSON 耗時及截圖：忽略的 `test-results/long-book/`。
- `generation.json` 記錄基本漢字數及 Rust 耗時，`desktop-results.json` 為最新兩種情境，`epub-integrity.json` 為獨立解包檢查。

```powershell
cargo run --release --manifest-path src-tauri/Cargo.toml --example long_book -- test-results/long-book
java '-Dfile.encoding=UTF-8' -jar tools/epubcheck-5.4.0/epubcheck.jar test-results/long-book/long-book.epub --locale en
npm run tauri -- build --debug --no-bundle
node tests/long-book.mjs
```

測試透過 debug 專用資料目錄復原內容，不使用或覆寫私人書稿。`tests/long-book.mjs` 會保留成功或失敗報告；原生檔案選擇器的互動另有前次驗收，本次正式存檔及匯出以 Rust 工具測試。
