# 中文編輯原型規格

日期：2026-12-02。使用者已選定 Rust 核心＋WebView，使用 Tauri＋ProseMirror 驗證後續正式開發的可行性。

## 本次範圍
- Windows Tauri 桌面視窗，單章範例，TypeScript／HTML／CSS 編輯介面，無 React 等應用框架。
- ProseMirror 語意節點：文件、標題、段落、文字、原子型 Ruby；支援粗體、純文字多段貼上、復原與重做。
- 橫排／vertical-rl 切換只改畫布呈現，不改文件內容；不自行覆寫方向鍵，先驗證瀏覽器與 ProseMirror 行為。
- Ruby 以選取同段純文字建立，面板編輯註音；點選後可修改或移除。註音不直接在 rt 內編輯。新增時保留基底文字的粗體。
- compositionstart／update／end 與 beforeinput 的事件面板，只記類型及長度，不記輸入文字；組字期間停用排版、Ruby、復原及 Rust 檢查按鈕。
- Rust inspect_document 命令驗證支援的節點、層級及標記，拒絕空 Ruby／未知節點；文件上限 2 MB，回傳原 JSON、Unicode scalar 字元數與 Ruby 數量。

## 內容來源與歷程
原型以 ProseMirror EditorState 作為工作中內容及唯一編輯歷程；只有手動按下檢查才把完整 JSON 快照送至 Rust，不傳每次按鍵、不重建組字中的 DOM，也不聲稱已完成正式 Rust 書籍模型或持久化。

檢查回應只與當次快照比較，不套回畫布；若回應期間 revision 已改變，提示重新檢查。此處沒有跨程序文字位置協定；ProseMirror 的位置採其自身 UTF-16 文件位置，不當作 Rust UTF-8 位元組索引。正式階段再實作穩定 ID、revision 與書籍模型契約。

復原／重做由 prosemirror-history 管理；Ruby 操作與貼上建立歷程邊界。一般連續輸入的分組沿用上游行為，真實 IME 提交與立即復原的時序仍需進一步驗證。

## 驗證門檻
1. 模型測試：Ruby 新增、格式保留、拒絕空／跨段選取、JSON 往返及復原／重做。
2. Edge 實際渲染：Ruby 新增／修改／移除、直排四向鍵基本移動、模式切換不改內容、文字輸入、貼上及歷程。
3. Tauri 實際渲染：WebView2 與 Rust IPC 往返、內嵌前端 EXE 不依賴 Vite 可啟動。
4. 真實 Windows IME：分開紀錄基本組字／候選窗／提交與完整注音、倉頡、跨 DPI、長文及 Ruby 邊界案例；未做的項目保持待驗證。

## 不包含
完整書籍模型、章節切換、專案儲存、自動復原、EPUB 匯出、精確分頁、直排內橫排、安裝包及簽章。畫面提供無存檔提醒，不把瀏覽器 beforeunload 當作可靠的桌面關閉保護。

實際命令見 [開發說明](../docs/development.md)，結果與限制見 [驗證紀錄](../docs/prototype-validation.md)。
