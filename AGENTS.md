# frontBook 專案慣例

## 專案定位
- 本專案為中文 EPUB 3 所見即所得編輯軟體，以 Windows、macOS、Linux 共用原始碼為目標，Windows 優先驗證；目前支援新書及無 DRM 的 EPUB 2／3 流式書籍匯入；匯入範圍與驗收見 docs/epub-import.md。
- 已選定 Rust 核心＋Tauri 2＋ProseMirror；介面採 TypeScript／HTML／CSS。Windows 採 WebView2、macOS 採 WKWebView、Linux 採 WebKitGTK。現有程式已具備新書編輯、專案儲存、復原與 EPUB 匯出；Windows 及 WSL2 Ubuntu Linux 已建置；Linux 已完成原生 WebKitGTK 基本操作，完整驗收狀態見 tasks/todo.md。
- 遵循 spec/cross-platform.md：核心不綁定 Windows API，系統整合集中處理，路徑使用平台適用 API，快捷鍵與字型支援平台差異。支援某平台前須完成該平台的建置與編輯實測。
- Cargo 設定位於 src-tauri/Cargo.toml，前端設定位於 package.json；GitHub 目標為 SamLaio/frontBook；遠端操作依當前任務授權執行，不自行擴充功能範圍。
- 使用者提供的功能規劃屬產品願景，不代表功能已完成；實作前另行確認範圍及驗收條件。

## 授權
- 自有程式碼採 GPL-3.0-or-later；完整條文位於 LICENSE。發布包須包含 LICENSE、對應原始碼連結及第三方授權。

## 文件語言
- 所有自行撰寫的說明、文件、介面文字及使用者回覆一律使用正體中文（臺灣用語），包含 README、慣例檔、技能文件、release notes、操作說明與進度訊息。
- 程式識別字、API、檔名、外部產品名稱及第三方授權保留適合的原文；使用者當次明確指示優先。

## 文件分工
- README.md 僅放產品功能、安裝與使用方式，可連結其他文件，不堆入修改歷程或內部整理紀錄。
- 新增、調整、修正及遷移等版本紀錄放根目錄 CHANGELOG.md，隨原始碼維護；發版時由對應版本紀錄整理 release notes。被忽略的發版文件不能作為唯一變更紀錄。
- CHANGELOG 與 release notes 固定採「版本、日期、新增／修改／刪除內容」格式，只寫已完成的具體變更。已完成且提交的修改列入對應版本，不使用「尚未發行」「本機版本」「不代表已發布」等狀態標籤或免責敘述。
- 測試執行紀錄、內部操作歷程及待辦事項另存適合文件，不混入版本紀錄。此格式不取代實際發布操作與授權。
- 開發、建置、測試及簽章說明放 docs/development.md；原型實測結果放 docs/prototype-validation.md，構想放 spec/，待辦放 tasks/todo.md。

## Git 操作授權
- 建立公開儲存庫、commit、push、tag 與 release 均須有當前任務的明確授權。
- 使用者明確要求 commit、push 或 release 後，授權延續至該任務完成；後續補充訊息不自動撤銷未完成任務的授權。未包含在任務內的後續發布須另獲授權。
- 讀取狀態、修改檔案、建置、測試及產出本機 artifact 可執行；index、history、分支、tag、遠端與 release 變更須有相應授權。
- commit、push、tag、release 與資產上傳分別確認授權範圍；撰寫本檔不授權上述操作。

## Commit 前檢查
- 確認變更符合需求範圍，完成適用驗證及相關文件更新。
- 檢查完整差異與 staged 檔案，排除秘密、個人設定、暫存檔及建置產物。
- 純文件變更核對內容即可；程式變更依 docs/development.md 執行適用檢查。不以合成事件或直接插入中文字宣稱真實 IME 通過。

## Push 前檢查
- 先確認 push 授權、目標遠端、分支及待推送 commits，並核對版本與文件。
- 遠端使用 https://github.com/SamLaio/frontBook.git，建立或推送仍須有任務授權。

## 應用程式占用處理
- 使用者已授權：更新、建置或打包遇到 frontBook 開著並占用執行檔時，自行關閉該專案的 frontBook 視窗後繼續，不再詢問。優先正常關閉；若有未儲存內容，先保存或保留有效復原資料，不直接放棄唯一原稿。不關閉無關程式。

## Windows EXE／macOS App／Linux 產物產出前版本檢查
- 目前產出 Windows EXE，安裝包及簽章尚未設定，bundle.active 為 false。
- macOS App 尚未建置，Linux 已完成 WSL2 Ubuntu debug 原生建置及隔離 Xvfb 操作；各平台與 CPU 架構分別產出並記錄驗證，不將 Windows 結果當作跨平台通過。
- 核對 src-tauri/Cargo.toml、src-tauri/tauri.conf.json 與 package.json 的版本一致；鎖定檔隨對應套件管理器更新並追蹤。
- 區分同一發布來源的重建、尚未發布的本機測試版、已發布後的新內容。正式發布的程式變更須提升版本，不覆蓋舊正式版本代表新程式；使用者明確版本指示優先。
- 匯出 EPUB 為書籍內容產物，不直接套用應用程式版本；依使用者指示，匯出直接由 Rust 產生，產生 EPUB 後必須通過內建「格式檢查」，檢查實際封裝、結構、參照與資源，不依賴 Java 或外部 EPUBCheck。EPUBCheck 5.4.0 僅作開發回歸驗證。

## Release 前檢查
- 確認獨立的 release、tag 與附件上傳授權，以及發布平台與來源 commit。
- 核對版本、release notes、建置產物、必要測試及附件內容；以 GitHub Releases 發布，附件須與 tag 對應的已驗證產物一致。
- 本機打包與遠端發布為不同操作，不因產出本機檔案而自動發布。

## Release 輸出慣例
- 僅整理操作文件或發布包、主體程式未修改時，依使用者慣例維持應用程式版號，更新同版附件並說明打包調整，不移動既有程式碼 tag。
- 可攜 ZIP 根目錄只放 frontbook.exe、操作說明.md、LICENSE 與 third-party-licenses/；操作說明由 README 加上該版本原始碼資訊產生。開發／驗收紀錄留在原始碼，第三方套件清單置於授權資料夾內；打包使用明確收錄清單。
- GitHub Release 每個平台／架構只上傳可攜 ZIP 及該 ZIP 的 .sha256；不得另外上傳 EXE、EXE 的校驗檔、LICENSE 或 source-info.txt。執行檔、使用說明、自有與第三方授權及對應原始碼連結保留在 ZIP 內。GitHub 自動產生的 Source code 下載保留。
- 本機及未來發版輸出統一放 release/<版本>/；EXE、ZIP、SHA256 與 release notes 直接放在同一版本目錄，不另加 rust 或平台資料夾。平台／架構差異以產物檔名區分。
- dist/ 專供 Vite 前端建置，release/ 專供打包，避免互相覆蓋。dist/、release/、artifacts/、各層 target/、node_modules/、src-tauri/gen/、test-results/ 及測試匯出的書籍不提交。原始碼形式的書籍測試資料可按需求追蹤。
- 若提供 ZIP，僅包含該平台執行所需檔案、使用說明及適用授權；不含秘密、快取與開發暫存檔。打包後核對清單及解壓檔案雜湊，確認與已驗證產物一致。

## 簽章設定慣例
- 目前無簽章設定、金鑰或憑證，不自行新增。
- 平台確定後分別訂定 Windows Authenticode、macOS signing／notarization 或實際採用的更新簽章流程，不混用不同簽章機制。
- 秘密僅記錄存放位置、環境變數名稱及讀取方式；不得讀取、輸出或提交私鑰與密碼。

## Git Ignore 規則
- 忽略 Rust 建置目錄 target/、發版目錄 dist/ 與本機秘密 .env；可追蹤不含秘密的 .env.example。
- 未來作為應用程式的 Cargo.lock 應納入版本控制，不予忽略。

<!-- graft:start -->
## Graft — repo context graph

This repo is indexed in `graft/`: small linked markdown nodes that explain each
system and carry exact file:line spans, kept in sync with the code through git.

For ANY task here — understanding how something works, finding where code lives,
or scoping a change — get context from the graph before grepping or opening
source files. Re-ask freely (it's cheap) and reuse literal identifiers you
already have (symbol, error string, file name) as the query. New to this repo?
Run `graft map` first — a token-budgeted orientation (dir clusters, hubs,
hotspots), no LLM, no key.

- Run `graft ask "<your question>" --source` → ranked nodes with the relevant
  code spans inlined (each hit's ≤8-line crux by default; `--full` for whole
  definitions when the crux isn't enough). Match the tool to the task shape:
  for understanding or editing, the top node IS the answer — cite its
  `covers:` file:line spans and edit straight from `--source`. For
  exhaustive tasks ("every occurrence / every caller of this pattern"), ranked
  results are top-N, not complete — run `graft grep "<literal>"` instead
  (exhaustive over indexed files, grouped by enclosing symbol), falling back
  to raw `grep -rn` only for unindexed files.
- `graft skeleton <file>` → every definition's signature + span, ~10× cheaper
  than reading the file; use it to skim an API surface.
- `graft callers <symbol>` gives precomputed, exact edges — who calls this.
  Add `--direction out` for what it calls, or `--depth N` to walk
  transitively for the full blast radius. For structural questions, skip
  ranking and use this directly.
- Or browse: `graft/INDEX.md` lists every node; follow the links.
- Monorepos and folders of multiple repos rank fairly across sub-projects —
  hits carry `[scope/]` labels naming which one they're from. Narrow with
  `graft ask "<task>" --in <scope>/` once you know where you're working.

If a returned span is truncated ("+N more lines"), open the file at that exact
range before finalizing. Only open source files when a node genuinely lacks a
needed detail, and then at the exact file:line the node points to — never
re-read whole files.

After big code changes, refresh the graph with `graft build` (deterministic,
no API key, $0).
<!-- graft:end -->
