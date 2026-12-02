# Windows Rust GUI 評估

查證日期：2026-12-02。本文是文件與原始碼研究，沒有建置原型或實測輸入法；研究當時的建議不等於已完成選型；後續使用者已選定 Tauri＋ProseMirror，見下方決策更新。已確認 Windows 優先、第一版建立新書、不匯入既有 EPUB。

## 建議
優先驗證 Tauri 2 + WebView2 + ProseMirror，以 Rust 負責書籍模型、檔案與 EPUB 引擎，以 TypeScript／HTML／CSS 實作編輯介面。若要求全部自有程式碼都採 Rust，則此方案不符合，不能默認通過。純 Rust 路線可評估 Windows API + DirectWrite + TSF，但需要承擔自製編輯引擎的工作量。

本建議是依能力與缺口推論，尚無比較效能測量。先驗證編輯行為，再確定 GUI，避免先完成外框才發現直排不可用。

## 方案比較
| 方案 | 中文輸入法 | 真直排編輯 | 語意富文字 | 本案判斷 |
| --- | --- | --- | --- | --- |
| Tauri 2 + WebView2 + ProseMirror | 有瀏覽器及編輯器 composition 機制，仍須測 Windows 輸入法 | CSS 提供排版基礎；鍵盤、選取、候選窗未獲端到端保證 | 可自訂節點、標記與 NodeView；Ruby、註腳仍需開發 | 第一順位原型，需接受非 Rust 前端 |
| egui／eframe | 有 IME 事件整合，不能據此認定所有輸入法可用 | 未取得現成標準元件支援本案需求的證據 | TextEdit 為字串編輯；顯示格式不等於結構化書籍編輯 | 適合工具介面，本案畫布缺口大 |
| iced | 有文字編輯與輸入事件基礎，需指定版本實測 | 未取得現成直排富文字編輯保證 | 官方 text_editor 是多行文字輸入，需補語意文件與物件操作 | 不作第一順位 |
| Slint | 有文字輸入、選取與復原介面，需實測後端 | 未取得標準 TextInput 的直排／Ruby 編輯保證 | TextInput／TextEdit 與樣式文字顯示不能視為完整書籍編輯器 | 可做應用外框，畫布仍需大量開發；另有 Slint 宣告語言 |
| Rust + Win32／DirectWrite／TSF | TSF 提供輸入服務，須實作文字存取與選取整合 | DirectWrite 明確提供真直排排版 API；編輯行為須自行實作 | 自製節點、排版、命中測試、復原及匯出映射 | 全 Rust 自有程式碼的候選，成本與維護風險最高 |

「未取得證據」不是斷言永遠不支援。GUI 版本與後端會演進，正式選型須鎖定版本重新驗證。不以套件名稱或純 Rust 標籤代替編輯能力驗證。

## 官方依據
- [Tauri 架構](https://v2.tauri.app/concept/architecture/)與[程序模型](https://v2.tauri.app/concept/process-model/)說明 Rust 核心與 WebView 前端，Windows 使用 WebView2。Tauri 本身不是富文字編輯器。
- [Microsoft WebView2 部署](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)區分 Evergreen 與 Fixed Version runtime。離線應用仍需處理 runtime 安裝與更新；不能假設每台機器都有合用版本。原型記錄實際 runtime 版本，正式部署方案另定。
- [W3C Writing Modes](https://www.w3.org/TR/css-writing-modes-3/)定義 vertical-rl、文字方向與 text-combine-upright；[CSS Ruby](https://www.w3.org/TR/css-ruby-1/)定義註音排版。這些是排版規範，不是編輯器 IME 或游標相容性認證。
- [ProseMirror EditorView 原始碼](https://github.com/ProseMirror/prosemirror-view/blob/master/src/index.ts)包含 composition 狀態、自訂 NodeView 及交易介面；[鍵盤處理](https://github.com/ProseMirror/prosemirror-view/blob/master/src/capturekeys.ts)有方向鍵與節點選取邏輯。因此不能僅加 writing-mode 就認定所有編輯命令自動適配直排。
- [iced text_editor](https://docs.iced.rs/iced/widget/text_editor/index.html)將標準元件描述為多行文字輸入，包含內容、游標、動作與 highlighting。所查 docs 端點顯示開發版本，不能直接當作已選定穩定版能力。
- [Slint TextInput](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput/)列出文字、選取、複製貼上、undo／redo 等介面，且低階元件的游標捲動需由外層處理；不能把 vertical-alignment 誤讀成直排。
- [egui 官方原始碼](https://github.com/emilk/egui/tree/main/crates/egui/src/widgets/text_edit)提供 TextEdit；[輸入事件定義](https://github.com/emilk/egui/blob/main/crates/egui/src/data/input.rs)可用於核對 IME 接點。標準文字元件與 EPUB 結構化編輯需求仍有差距。
- [Microsoft DirectWrite 直排](https://learn.microsoft.com/en-us/windows/win32/directwrite/vertical-text)提供 top-to-bottom reading direction 與 right-to-left flow；[DirectWrite 概述](https://learn.microsoft.com/en-us/windows/win32/directwrite/direct-write-portal)包含排版、繪製及命中測試；[TSF](https://learn.microsoft.com/en-us/windows/win32/tsf/text-services-framework)提供進階文字輸入服務。由此推論原生路線可行，但這些 API 並未直接提供 EPUB 編輯器。

## WebView 原型的必要設計
1. 先採 ProseMirror 核心與最少節點；暫不引入 React 或大型元件套件，也不直接以裸 contenteditable 當正式編輯器。Tiptap 等包裝層不是直排相容性的證明。
2. Ruby 第一版可用獨立屬性面板修改基底文字與註音，畫布呈現 Ruby；先避免讓游標任意進入 rt 子節點。仍須驗證節點前後輸入、選取與刪除。
3. Rust 保存可接受的語意模型與持久資料；前端需要暫存 EditorState、選取與組字狀態，不可能每個按鍵都等待 Rust 再重建整份 DOM。
4. 組字期間不從後端覆蓋編輯 DOM。交易帶章節 ID、revision 與操作序號，明訂確認、拒絕及復原規則；章節切換前確認同步，儲存只能使用已確認版本。這是對單一內容來源原則的實作細化，不是讓兩套模型各自寫檔。
5. UTF-16 的前端位置與 Rust UTF-8 位元組索引不能直接混用。契約需定義位置單位與映射，測試罕用字、代理對、emoji 及組合字。
6. 統一由一個編輯歷程負責內容 undo／redo；跨章節結構操作另訂整合規則，避免瀏覽器原生 undo、編輯器歷程及 Rust 歷程互相競爭。
7. 預覽與 EPUB 匯出採同一套語意與樣式約定，但 EPUB 仍由 Rust serializer 輸出，不能把畫布 innerHTML 直接封裝。

## 原型操作清單與通過門檻
以下均未測試。原型紀錄 Windows 組建、GUI／編輯器／runtime 版本、輸入法及顯示縮放。每個情境需在橫排與 vertical-rl 下完成。

| 項目 | 操作與完成條件 |
| --- | --- |
| IME | Microsoft 注音、倉頡連續輸入、選字、取消及重新組字；沒有漏字、重字或組字被提前提交 |
| 候選窗 | 捲動、縮放 100%／150%／200%、改變視窗及移至不同 DPI 螢幕後，候選窗貼近實際游標、不遮蔽主要編輯位置 |
| 游標與選取 | 四向鍵、Shift 選取、Home／End、滑鼠跨行及跨段選取；方向符合所見版面，選取與操作目標一致 |
| 段落與物件 | Enter、Backspace、Delete 在段首尾、圖片、Ruby、直排內橫排及註腳旁操作，結構與文字都正確 |
| 組字與工具列 | 組字途中切樣式、點工具列、切章節或儲存，不遺失未完成文字；規定何時完成或取消組字 |
| 歷程 | 輸入、貼上、改樣式、刪物件後 undo／redo；再次儲存與重開得到相同內容 |
| 模型往返 | 前端交易 → Rust → 序列化 → 重開及 EPUB，文字、ID、Ruby 與參照一致 |
| 章節負載 | 固定 1 萬字與 5 萬字含圖片測試章節；記錄輸入、選取及切換延遲與記憶體，依實測訂效能門檻 |

任何漏字、重字、錯誤刪除或復原損毀皆阻擋選型。候選窗及直排移動若需修補，先做可重現案例並確認修補不破壞橫排；若必須大幅 fork 上游，重新比較方案，不直接投入正式功能。

## 後續決策
- 優先回答是否接受 Rust 核心搭配 TypeScript 編輯介面。
- 接受：只做 WebView2／ProseMirror 可行性原型，通過清單後再決定正式方案與鎖定版本。
- 不接受：先以 Rust Windows API 驗證 DirectWrite 直排與 TSF，不先建完整應用外框；同步評估第一版工期與範圍。
- 本次不勾選 T02 完成，因文件研究不能取代原型實測。

## 決策更新（2026-12-02）
使用者已接受 Rust 核心＋WebView，選定 Tauri＋ProseMirror 製作原型。已建立程式與部分驗證；先前的條件式建議保留作比較依據，目前實作依 spec/editor-prototype.md，結果見 docs/prototype-validation.md。T02 仍有具名輸入法、立即復原時序及選取／DPI 案例未完成。
