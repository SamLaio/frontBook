# 開發驗證工具

EPUBCheck 5.4.0 僅用於開發交叉驗證，不隨應用程式發行，也不需加入 Git。

在專案根目錄執行 `powershell -NoProfile -ExecutionPolicy Bypass -File tools/setup-epubcheck.ps1`，會從 [W3C 官方發行頁](https://github.com/w3c/epubcheck/releases/tag/v5.4.0) 下載並核對固定 SHA256，保留原始 JAR、lib 與授權文件。

測試需要 Java 8 以上；程式的 EPUB 匯出與內建格式檢查不需要 Java。執行範例：

```powershell
java '-Dfile.encoding=UTF-8' -jar tools/epubcheck-5.4.0/epubcheck.jar book.epub
```
