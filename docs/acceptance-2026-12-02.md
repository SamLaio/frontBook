# 2026-12-02 補充驗收

## 結果與適用範圍

這次補做原生輸入法、閱讀器、Linux 建置及資料可攜性，修正一項實際發現的復原錯誤。仍沒有 macOS 主機，也未完成實體多螢幕、完整候選重選及 Linux IME 驗收。

| 項目 | 環境與結果 |
| --- | --- |
| 輸入法辨識 | Windows 使用者設定與 TIP 登錄核實為嘸蝦米及 Microsoft Bopomofo（注音）；沒有倉頡設定。未擅自更換使用者的輸入法清單。 |
| 嘸蝦米 | 原生按鍵 L→候選「六」→空白提交；候選停留約十秒後，一次 Ctrl+Z 還原，Ctrl+Y 可重做。修正前會退回 L，修正後回到輸入前。 |
| Microsoft 注音 | 原生按鍵 s／u／3 形成「你」，Enter 提交，橫排及直排一次復原通過；s→Escape 取消不留殘字，直排組字位置可見。未以這些基本案例宣稱完整詞句連續輸入與候選重選均已通過。 |
| 長組字回歸 | Chromium 原生 CDP composition 路徑：候選停留超過 600 ms、提交、一次復原／重做；另跑二十次連續組字與取消案例。 |
| 選取與顯示模擬 | Chromium／WebKit，1／1.25／2 倍 deviceScaleFactor，900×640／1440×1000／1920×1080；Ruby、跨段及跨欄選取、方向鍵選取、刪除復原一致。這是瀏覽器模擬，不是實體 DPI／多螢幕驗收。 |
| Linux 核心 | WSL2 Ubuntu 24.04.1 x86_64、Rust 1.100.1、WebKitGTK 2.52.6；cargo test --all-targets 六項整合測試通過，包含 Java／EPUBCheck。 |
| Linux 桌面 | 使用 tauri-driver 2.2.0、原生 WebKitWebDriver 與隔離 Xvfb。實際 Tauri 程式可啟動，中文輸入、罕用字貼上、Ruby、橫直排、復原重做、Rust 預覽、XHTML、草稿寫入通過。並非 Playwright WebKit 替身。 |
| 專案可攜性 | 含圖片、封面、Ruby、註腳、跨章連結與 Unicode 的同一專案，Windows→Linux 中文路徑重開儲存→Windows 再開，三份專案 SHA256 相同。三份 EPUB 所有解壓項目除 dcterms:modified 時間外相同；Linux 成品 EPUBCheck 0 錯誤／0 警告。 |

WebKitWebDriver 的同次按鍵命令有修飾鍵狀態差異，且非 BMP 按鍵文字會被略過。測試將修飾鍵分開送出，罕用字另經應用程式貼上入口驗證；不把驅動器限制當成應用程式輸入成功。

## 閱讀器檢查

測試檔為 Rust fixture 產生的直排綜合書，亦核對原生 Windows 匯出的同內容成品。閱讀器使用獨立測試資料，不操作使用者書庫內容。

| 閱讀器 | 封面／圖片 | 目錄／跨章 | 註腳往返 | Ruby／直排與 Unicode |
| --- | --- | --- | --- | --- |
| Thorium 3.5.1，Ubuntu／Xvfb | 正常 | 階層目錄及跨章連結正常 | 彈出註腳、返回本文正常 | Ruby 與直排正常，第二章罕用字與 emoji 可見 |
| SumatraPDF 3.6.1 portable，Windows | 正常 | 目錄及跨章連結正常 | 參照跳轉及返回本文正常 | 會改成橫排；Ruby 呈現與 Thorium 不同，罕用字有缺字。不可作直排一致性的通過證據 |

兩種環境均已完成檢查，但有明確相容性差異。直排閱讀以本次通過的 Thorium 為驗證基準；不承諾所有閱讀器相同。Adobe Digital Editions 4.5.12 未取得穩定的測試書呈現，不列為通過。Calibre 啟動命令遭自動核准審查拒絕，工具只提供 blocked by policy，改用上述兩個閱讀器完成檢查。

Thorium 啟動時加入診斷埠會退出，本次以正常啟動及原生 X11 畫面操作驗證，未修改其安全設定。官方下載及測試工具來源：[Thorium 3.5.1](https://github.com/edrlab/thorium-reader/releases/tag/v3.5.1)、[SumatraPDF](https://www.sumatrapdfreader.org/download-free-pdf-viewer)、[Tauri WebDriver](https://v2.tauri.app/develop/tests/webdriver/)、[Linux 先決條件](https://v2.tauri.app/start/prerequisites/)。

## 修正的問題

原本每 600 ms 將一般文字分成新的復原步驟，也錯誤套用到尚未完成的同一次組字；最後一筆 ProseMirror 交易又可能在 compositionend 後送出，造成提交內容與組字碼被拆開。現在同一個 IME 群組不受閒置門檻切割，並使用交易的 composition metadata 辨識延後提交，不再用延遲計時器切斷它。

新增模型與瀏覽器原生組字測試，先確認修正前均失敗，再修正並通過，最後以嘸蝦米／注音真實按鍵重測。一般打字仍保留 600 ms 合併門檻，最多六十步。

## 證據及重跑

- `tests/ime-history.mjs`、`tests/editor-acceptance.mjs`：先啟動 npm run dev，再用 node 執行。
- `tests/ime-observe.mjs`：只連接自行啟動、診斷埠 9238 的隔離測試程式，記錄原生事件；不可對私人書稿啟用。
- `tests/linux-webdriver.py`：Linux 須安裝原生建置依賴、Java、webkit2gtk-driver、xvfb、xauth 及 tauri-driver；FRONTBOOK_LINUX_EXE 指定實際 EXE，預設為本次測試位置。
- `src-tauri/examples/roundtrip.rs`、`tests/portability-check.py`：各平台先以 Rust 重開同一份專案並匯出，再比對項目。
- 忽略的 `test-results/` 保留 ime-events.json、editor-acceptance.json、linux-webkitgtk.json／png、portable/result.json 及 thorium-*.png；Windows 閱讀器與原生 IME 畫面保留於本次工具操作紀錄。

## 仍未完成

- macOS 建置、WKWebView、Command 快捷鍵及跨 macOS 資料往返。
- 倉頡（未安裝）、完整詞句與候選重選、長時間真實 IME 輸入。
- 實體多螢幕切換與 Windows 系統 DPI 變更。
- Linux ibus／fcitx、Wayland／X11 實際輸入法；本次 Xvfb 測試不涵蓋這些項目。
