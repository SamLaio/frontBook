# 原型驗證紀錄

日期：2026-12-02。這是可行性驗證，不是正式編輯器驗收。來源：[原型規格](../spec/editor-prototype.md)。

## 環境與證據範圍
Windows 10 組建 19045，Rust 1.98.0，Node 24.22.3，Tauri 2.13.0，WebView2 回報 Edg/158.0.4370.45。詳細套件版本見鎖定檔。實機操作經 Windows 原生鍵盤輸入與候選窗觀察；自動操作使用獨立 Edge 與原型 WebView2，沒有操作使用者的瀏覽器設定檔。

## 中文輸入法
- 已觀察：原型橫排及直排收到真實 compositionstart／update／end，組字期間停用排版與 Ruby 工具，候選窗出現在輸入位置附近，可提交中文字「六」。
- 已觀察：橫排提交的字可用 Ctrl+Z 移除、Ctrl+Y 恢復；直排也完成提交及稍後的復原操作。
- 限制：目前啟用的輸入法名稱及鍵盤配置未核實，不能標記為「Microsoft 注音與倉頡均通過」。未調整或新增系統輸入法。
- 待追查：直排在提交後立刻送出 Ctrl+Z 時，第一次操作未生效；稍後重按可復原。連續組字與重做的歷程邊界也需用明確輸入法及逐步快照重現，不能據此宣稱逐次組字的復原完全可靠。
- 待測：指定注音與倉頡的連續組字、選字／重選、取消、長句、Ruby 旁輸入、不同 DPI 與跨螢幕。合成 CompositionEvent 僅檢查事件面板及工具防護，直接插入中文僅檢查文字路徑，兩者均不代替真實 IME。

## 直排
- Edge 實際渲染確認 writing-mode 為 vertical-rl；橫直排切換前後的文件 JSON 一致。
- 基本方向鍵案例通過：向上前一字、向下回原位、向右前一欄、向左下一欄；同一案例已加入瀏覽器測試。這不涵蓋全部節點邊界或選取行為。
- Tauri WebView2 已實際呈現直排及 Ruby，內嵌前端 EXE 也通過直排、輸入及 Rust 往返檢查。
- 待測：跨 Ruby／跨段方向鍵、跨欄滑鼠拖選、Shift 選取、長章節水平捲動與 100%／150%／200% 縮放。

## Ruby
- 模型測試通過新增、拒絕空／跨段選取、粗體保留、罕用字及 emoji 的 JSON 往返。
- Edge 及開發模式 WebView2 實際操作通過新增、修改註音、移除及復原。
- 本次修正：修改 Ruby 註音後保留節點選取，才能接續移除；套用 Ruby 保留原始文字標記。
- 限制：目前 Ruby 為原子節點，基底文字須移除 Ruby 後重編再套用；這是原型操作範圍，不是完整 Ruby 文字編輯體驗。

## 復原操作
- 模型與 UI 測試通過 Ruby 新增／修改／移除、中文直接插入與重做；多行純文字貼上另建歷程邊界，復原不連帶移除前一次輸入。
- 內嵌前端 EXE 已通過文字輸入 → 復原 → 重做 → Rust 往返一致。
- 真實 IME 的立即復原時序仍待追查，T02 整體維持未完成。

## 建置與自動檢查
- npm test：4 個模型測試通過。
- npm run test:browser：Edge 實際操作通過，無捕捉到的 console error／pageerror；測試需 Vite 先啟動。
- 開發模式 WebView2＋Rust IPC 的 browser 測試曾通過 Ruby、模式切換、內容輸入、組字防護與往返；後續新增的四向鍵及貼上案例目前僅在 Edge 重跑。
- cargo test --manifest-path src-tauri/Cargo.toml：2 個測試通過。
- Cargo fmt、Clippy（-D warnings）、TypeScript 型別檢查及 Vite 建置通過。
- npm run tauri -- build --debug --no-bundle：產出內嵌前端的 Windows EXE。
- npm run test:desktop：內嵌前端 EXE 的直排、文字輸入、復原／重做及 Rust IPC 通過，實際網址 http://tauri.localhost/，不依賴 Vite。
- npm install 當次回報 0 個已知漏洞；未執行完整 Rust 相依套件弱點稽核。

截圖與 runtime 記錄位於不提交的 test-results/。瀏覽器自動化工具未提供 Chrome DevTools MCP，因此本次使用本機 Playwright／CDP 與 Windows 原生操作驗證。尚未宣稱完整無障礙、長文效能或閱讀器相容性通過。

## 後續判斷
技術路線足以繼續原型驗證，但先完成輸入法具名測試及立即復原問題的重現／判定，再通過檢查點 A。原型只有記憶體中的單章文件及手動 Rust 檢查，不包含檔案儲存或 EPUB 匯出。

## 空白行內標記儲存回歸

空白 Ruby／直排內橫排與空段落可儲存並重開；非空 Ruby 仍檢查註音，結構性空節點仍拒絕。13 項 Rust 測試通過，含空標記 EPUBCheck 零錯誤零警告；Windows tests/empty-inline-desktop.mjs 驗證復原、編輯、自動復原寫入與預覽通過。

## Rust 直接匯出

Windows debug EXE 在 PATH 僅保留 Windows System32 的環境，經原生存檔對話框成功匯出 EPUB，確認 ZIP 標頭及介面成功訊息。匯出命令不再啟動 Java；EPUBCheck 僅保留開發回歸工具。可攜包不含 jar 與驗證器目錄。

## Rust 格式檢查

13 項書籍流程與 11 項格式檢查測試通過，含損毀 ZIP／XML、不安全路徑、DTD／實體、重複 ID、失效資源／錨點、錯誤 OPF／閱讀順序、圖片與 CSS 資源。Clippy 全目標無警告；Windows 獨立格式檢查、必要資料提示、未儲存狀態保留，以及無 Java PATH 的原生對話框匯出通過。Chromium／WebKit 大小視窗佈局及分區捲動通過。
