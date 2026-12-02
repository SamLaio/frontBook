# frontBook

在本機製作、編輯中文流式 EPUB 的桌面工具。

## 安裝

1. 從 [GitHub Releases](https://github.com/SamLaio/frontBook/releases/latest) 下載 Windows x86_64 ZIP。
2. 解壓到可寫入的資料夾，執行 `frontbook.exe`。目前為未簽章的可攜版，沒有安裝程式。
3. 若無法啟動，先安裝 Microsoft [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。編輯及匯出不需要 Java。

目前提供 Windows 執行檔；macOS 與 Linux 使用者可參考 [開發與建置](docs/development.md)。

## 開始使用

1. 按「新書」建立書籍，或按「開啟」選擇 `.frontbook`／無 DRM 的 EPUB 2、3 流式書籍。EPUB 會先顯示預覽與轉換差異，接受後才載入；來源檔不會直接覆寫。
2. 左側「檔案」頁管理章節、樣式與圖片；中央編輯正文。以樣式下拉選擇內文或 H1–H3，工具列提供粗體、清單、連結、圖片、表格與首行縮排。
3. 左下齒輪開啟設定頁。「書籍資料」可編輯書名、作者、譯者、語言、出版者及 ISBN；全書字級、行高、段距與介面配色也在此調整。
4. 左側「目錄」可點選跳轉，右上角編輯按鈕可調整順序、層級、名稱與目的位置，或依 H1–H3 自動產生。按「套用」才保留變更。
5. 左側搜尋頁可搜尋全書並跳轉，提供單筆或全部取代；空白替代文字表示刪除，每次操作都可復原。
6. 「儲存」保存 `.frontbook` 專案，圖片一併存入；再次儲存保留上一份 `.bak`。按「匯出 EPUB」會先執行內建格式檢查，通過後另存 EPUB 3。

## 常用操作

- 文件下方切換設計、原始碼及閱讀預覽；縮放與預覽寬度位於左下。原始碼目前唯讀，支援 XHTML／CSS 自動排版。
- 工具列可設定目前／選取段落的首行縮排，也可改用全書縮排或設定全書預設。
- 點圖片資源名稱可預覽，點圖片外圍、× 或 Esc 關閉；獨立的「插入」按鈕才會加入正文。對正文圖片按右鍵可編輯屬性。
- 左右面板邊界可拖曳調寬，書名列右側圖示可各自顯示／隱藏；版面設定會自動記住。
- Ctrl+S 儲存，Ctrl+Z 復原，Ctrl+Y 重做，Ctrl+F 搜尋。輸入法組字期間，先完成或取消組字再操作工具列。
- 異常結束後可選擇復原草稿，復原後請另存。自動復原不取代自行備份。

EPUB 匯入會轉換支援的內容與樣式，字型與分頁可能因閱讀器而不同。詳細操作與限制見 [匯入說明](docs/epub-import.md)、[目錄編輯](docs/toc-and-filenames.md) 及 [搜尋與取代](docs/search-and-toolbar.md)。

授權：GPL-3.0-or-later，見 [LICENSE](LICENSE)。
