# 格式檢查

上方「格式檢查」按鈕會以目前書籍產生記憶體中的 EPUB，直接由 Rust 檢查實際 ZIP 與內部文件，不產生使用者成品，也不改變儲存狀態。「匯出 EPUB」使用同一檢查器，通過後才以原子寫入儲存成品；有錯誤時保留原檔。

## 檢查範圍

- ZIP 可讀性、mimetype 首項／不壓縮／內容、重複及不安全路徑、解壓大小。
- container.xml 與 OPF 存在性、XML 格式與命名空間、書名／語言／識別碼／修改時間。
- manifest 資源 ID、路徑、媒體類型與實際檔案；spine 參照與 XHTML 閱讀順序。
- 唯一導覽文件、目錄清單及錨點；XHTML 基本層級、重複 ID、外部執行式內容及圖片替代文字。
- XHTML 連結、CSS 樣式表、圖片、封面及註腳連結的檔案與錨點參照。
- PNG／JPEG 解碼與尺寸、記憶體限制；CSS URL、import 資源參照及字串／URL 錯誤。

報告列出檔名、可取得的行號與錯誤訊息；章節錯誤可按「前往」回到對應章節。單次報告最多列出 200 項錯誤。ZIP 最多 10,000 項，單項解壓 64 MiB，總解壓 256 MiB；單份 XML 最多 2,000,000 個節點。不解析自訂 DTD／實體，不讀取 ZIP 外部路徑、不連網、不啟動 Java。

## 界線

本版針對 frontBook 目前產生的 EPUB 3、XHTML、CSS 與 PNG／JPEG。檢查基本文件結構與參照，不是完整 EPUBCheck、RELAX NG／Schematron 或全部 CSS 屬性文法的替代實作；不提供 EPUB 2、既有 EPUB 匯入、腳本或任意媒體的驗證。不評判閱讀器排版與無障礙品質。EPUBCheck 保留為開發產物的交叉驗證工具。

核心 API 位於 `src-tauri/src/format_check.rs`，`validate_epub(&[u8]) -> ValidationReport`；不依賴 Tauri。`epub::build` 產生記憶體內容，`epub::write` 檢查後才原子寫入。

XML 使用 [roxmltree](https://docs.rs/roxmltree/0.21.2/roxmltree/struct.ParsingOptions.html)，CSS 詞彙與 URL 使用 [cssparser](https://docs.rs/cssparser/0.38.0/cssparser/enum.Token.html)。
