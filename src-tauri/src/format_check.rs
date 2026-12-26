use crate::epub_container::{read_zip, resolve};
use roxmltree::{Document, Node, ParsingOptions};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    io::Cursor,
};

const OPF: &str = "http://www.idpf.org/2007/opf";
const XHTML: &str = "http://www.w3.org/1999/xhtml";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const EPUB: &str = "http://www.idpf.org/2007/ops";
const CONTAINER: &str = "urn:oasis:names:tc:opendocument:xmlns:container";

#[derive(Debug, Serialize)]
pub struct FormatIssue {
    pub path: String,
    pub line: Option<u32>,
    pub message: String,
}
#[derive(Debug, Default, Serialize)]
pub struct ValidationReport {
    pub files_checked: usize,
    pub issues: Vec<FormatIssue>,
}
impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
    pub fn summary(&self) -> String {
        if self.is_valid() {
            format!("格式檢查通過：已檢查 {} 個檔案。", self.files_checked)
        } else {
            format!(
                "格式檢查發現 {} 項錯誤：\n{}",
                self.issues.len(),
                self.issues
                    .iter()
                    .map(|i| format!(
                        "{}{}：{}",
                        i.path,
                        i.line.map(|l| format!(" 第 {l} 行")).unwrap_or_default(),
                        i.message
                    ))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        }
    }
    pub fn ensure_valid(&self) -> Result<(), String> {
        if self.is_valid() {
            Ok(())
        } else {
            Err(self.summary())
        }
    }
    fn issue(&mut self, path: &str, line: Option<u32>, message: impl Into<String>) {
        if self.issues.len() < 200 {
            self.issues.push(FormatIssue {
                path: path.into(),
                line,
                message: message.into(),
            });
        }
    }
    fn node(&mut self, path: &str, node: Node, message: impl Into<String>) {
        self.issue(
            path,
            Some(node.document().text_pos_at(node.range().start).row),
            message,
        );
    }
}
fn has(node: Node, ns: &str, name: &str) -> bool {
    node.has_tag_name((ns, name))
}
fn tokens(value: Option<&str>, token: &str) -> bool {
    value.is_some_and(|s| s.split_whitespace().any(|s| s == token))
}
fn xml(data: &[u8]) -> Result<Document<'_>, (Option<u32>, String)> {
    let text = std::str::from_utf8(data).map_err(|_| (None, "XML 不是 UTF-8。".to_string()))?;
    if text.contains("<!ENTITY")
        || text
            .match_indices("<!DOCTYPE")
            .any(|(i, _)| !text[i..].starts_with("<!DOCTYPE html>"))
    {
        return Err((None, "XML 不允許自訂 DTD 或實體。".into()));
    }
    Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: 2_000_000,
            ..Default::default()
        },
    )
    .map_err(|e| (Some(e.pos().row), format!("XML 格式錯誤：{e}")))
}
#[derive(Clone, Copy, PartialEq)]
enum CssBlock {
    Rules,
    Declarations,
    Value,
    Packaged,
}

pub fn validate_css(css: &str) -> Result<(), String> {
    if css.trim().is_empty() || css.contains("</") || css.contains('\0') {
        return Err("CSS 不可空白或包含 HTML 結束標籤、空字元。".into());
    }
    let mut parser = cssparser::Parser::new(css);
    let mut urls = Vec::new();
    css_urls(&mut parser, &mut urls, 0, false, CssBlock::Rules).map_err(|e| {
        let detail = match e.kind {
            cssparser::ParseErrorKind::Custom(message) => message,
            _ => "請檢查 CSS 的屬性、字串與括號。",
        };
        format!(
            "CSS 第 {} 行：{detail}",
            parser.current_source_location().line + 1
        )
    })?;
    for (url, line, face) in urls {
        let valid = url
            .strip_prefix("../fonts/")
            .or_else(|| {
                if face {
                    None
                } else {
                    url.strip_prefix("../images/")
                }
            })
            .is_some_and(|file| {
                !file.starts_with('.')
                    && !file.is_empty()
                    && file
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            });
        if !valid {
            return Err(format!(
                "CSS 第 {line} 行：只能引用書內的 ../fonts/ 字型或 ../images/ 圖片。"
            ));
        }
    }
    Ok(())
}

fn css_urls<'i>(
    parser: &mut cssparser::Parser<'i>,
    urls: &mut Vec<(String, u32, bool)>,
    depth: usize,
    in_face: bool,
    block: CssBlock,
) -> Result<(), cssparser::ParseError<&'static str>> {
    use cssparser::{ParseError, Token};
    if depth > 32 {
        return Err(ParseError::custom("CSS 巢狀層數超過限制。"));
    }
    let mut import = false;
    let mut face = false;
    let editing = block != CssBlock::Packaged;
    let mut pending = false;
    let mut group = false;
    loop {
        let line = parser.current_source_location().line + 1;
        let start = parser.position();
        let Ok(token) = parser.next_including_whitespace_and_comments().cloned() else {
            break;
        };
        if token.is_parse_error() {
            return Err(ParseError::custom("CSS 字串、URL 或括號語法錯誤。"));
        }
        if matches!(token, Token::WhiteSpace(_) | Token::Comment(_)) {
            if editing
                && matches!(token, Token::Comment(_))
                && !parser.slice_from(start).ends_with("*/")
            {
                return Err(ParseError::custom("註解缺少結尾 */。"));
            }
            continue;
        }
        if block == CssBlock::Declarations {
            if token == Token::Semicolon {
                pending = false;
                continue;
            }
            if !pending {
                if !matches!(token, Token::Ident(_)) || parser.expect_colon().is_err() {
                    return Err(ParseError::custom("請使用「屬性: 值;」格式。"));
                }
                if parser.is_exhausted() || parser.try_parse(|p| p.expect_semicolon()).is_ok() {
                    return Err(ParseError::custom("CSS 屬性缺少值。"));
                }
                pending = true;
                continue;
            }
            if matches!(token, Token::Colon | Token::CurlyBracketBlock) {
                return Err(ParseError::custom("請檢查 CSS 宣告之間是否缺少分號。"));
            }
        }
        if block == CssBlock::Rules {
            if matches!(token, Token::CurlyBracketBlock) && !pending {
                return Err(ParseError::custom("缺少 CSS 選擇器。"));
            }
            pending = !matches!(token, Token::CurlyBracketBlock);
        }
        match token {
            Token::AtKeyword(name) => {
                import = name.eq_ignore_ascii_case("import");
                face = name.eq_ignore_ascii_case("font-face");
                if editing {
                    group = matches!(
                        name.to_ascii_lowercase().as_str(),
                        "media" | "supports" | "keyframes" | "layer" | "container"
                    );
                    if !face && !group && !name.eq_ignore_ascii_case("page") {
                        return Err(ParseError::custom("不支援 @import 或此 CSS 規則。"));
                    }
                }
            }
            Token::QuotedString(value) if import => {
                urls.push((value.to_string(), line, false));
                import = false;
            }
            Token::UnquotedUrl(value) => {
                urls.push((value.to_string(), line, in_face));
                import = false;
            }
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                parser.parse_nested_block(|p| {
                    let value = p.expect_string()?.to_string();
                    p.expect_exhausted()?;
                    urls.push((value, line, in_face));
                    Ok(())
                })?;
                import = false;
            }
            Token::Function(ref name)
                if editing
                    && matches!(
                        name.to_ascii_lowercase().as_str(),
                        "image-set" | "-webkit-image-set" | "image" | "src" | "expression"
                    ) =>
            {
                return Err(ParseError::custom(
                    "此 CSS 函式可能載入外部資源，請改用書內的 url()。",
                ))
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                let curly = token == Token::CurlyBracketBlock;
                let next = if !editing {
                    CssBlock::Packaged
                } else if !curly {
                    CssBlock::Value
                } else if group {
                    CssBlock::Rules
                } else {
                    CssBlock::Declarations
                };
                let end = parser.parse_nested_block(|p| {
                    css_urls(p, urls, depth + 1, in_face || face, next)?;
                    Ok(p.position())
                })?;
                if editing && parser.position() == end {
                    return Err(ParseError::custom("CSS 缺少結尾括號。"));
                }
                if curly {
                    face = false;
                    group = false;
                }
                import = false;
            }
            _ => {
                import = false;
            }
        }
    }
    if pending && block == CssBlock::Rules {
        return Err(ParseError::custom("CSS 選擇器後缺少規則區塊。"));
    }
    Ok(())
}
/// 檢查 frontBook 支援的 EPUB 3 輸出；不讀取檔案系統、不連網或執行外部程式。
pub fn validate_epub(bytes: &[u8]) -> ValidationReport {
    let mut report = ValidationReport::default();
    let files = match read_zip(bytes, true) {
        Ok(f) => f,
        Err(e) => {
            report.issue("EPUB", None, e);
            return report;
        }
    };
    report.files_checked = files.len();
    let mut docs = BTreeMap::new();
    let mut ids: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    for (path, data) in &files {
        if [".xml", ".opf", ".xhtml", ".svg"]
            .iter()
            .any(|e| path.ends_with(e))
        {
            match xml(data) {
                Ok(doc) => {
                    let mut found = HashSet::new();
                    for node in doc.descendants().filter(Node::is_element) {
                        if let Some(id) = node.attribute("id") {
                            if id.is_empty() || !found.insert(id.to_string()) {
                                report.node(path, node, format!("ID 為空或重複：{id}"));
                            }
                        }
                    }
                    ids.insert(path.clone(), found);
                    docs.insert(path.clone(), doc);
                }
                Err((line, e)) => report.issue(path, line, e),
            }
        }
    }
    let Some(container) = docs.get("META-INF/container.xml") else {
        report.issue("META-INF/container.xml", None, "容器描述不存在或無法解析。");
        return report;
    };
    if !has(container.root_element(), CONTAINER, "container") {
        report.issue(
            "META-INF/container.xml",
            None,
            "容器描述的根元素或命名空間無效。",
        );
    }
    let rootfile = container.descendants().find(|n| {
        has(*n, CONTAINER, "rootfile")
            && n.attribute("media-type") == Some("application/oebps-package+xml")
    });
    let package_path = match rootfile
        .and_then(|n| n.attribute("full-path"))
        .and_then(|p| resolve("", p).ok())
    {
        Some((p, None)) => p,
        _ => {
            report.issue("META-INF/container.xml", None, "缺少有效的 OPF 路徑。");
            return report;
        }
    };
    let Some(package) = docs.get(&package_path) else {
        report.issue(&package_path, None, "OPF 不存在或無法解析。");
        return report;
    };
    let root = package.root_element();
    if !has(root, OPF, "package") || root.attribute("version") != Some("3.0") {
        report.node(
            &package_path,
            root,
            "OPF 根元素、命名空間或 EPUB 版本無效。",
        );
    }
    for (name, label) in [("title", "書名"), ("language", "語言")] {
        if !root
            .descendants()
            .any(|n| has(n, DC, name) && n.text().is_some_and(|s| !s.trim().is_empty()))
        {
            report.node(&package_path, root, format!("缺少{label}。"));
        }
    }
    if !root.attribute("unique-identifier").is_some_and(|id| {
        root.descendants().any(|n| {
            has(n, DC, "identifier")
                && n.attribute("id") == Some(id)
                && n.text().is_some_and(|s| !s.trim().is_empty())
        })
    }) {
        report.node(&package_path, root, "書籍識別碼不存在或無效。");
    }
    if !root.descendants().any(|n| {
        has(n, OPF, "meta")
            && n.attribute("property") == Some("dcterms:modified")
            && n.text().is_some_and(|s| !s.trim().is_empty())
    }) {
        report.node(&package_path, root, "缺少修改時間。");
    }
    let mut manifest = BTreeMap::new();
    let mut resources = BTreeMap::new();
    let mut navs = Vec::new();
    for node in root.descendants().filter(|n| has(*n, OPF, "item")) {
        let id = node.attribute("id").unwrap_or("");
        let media = node.attribute("media-type").unwrap_or("");
        let uri = node.attribute("href").unwrap_or("");
        let (target, fragment) = match resolve(&package_path, uri) {
            Ok(t) => t,
            Err(e) => {
                report.node(&package_path, node, e);
                continue;
            }
        };
        if id.is_empty() || uri.is_empty() || fragment.is_some() {
            report.node(&package_path, node, "資源清單的 ID 或路徑無效。");
            continue;
        }
        if !files.contains_key(&target) {
            report.node(&package_path, node, format!("資源不存在：{target}"));
        }
        if manifest
            .insert(id.to_string(), (target.clone(), media.to_string()))
            .is_some()
            || resources
                .insert(target.clone(), media.to_string())
                .is_some()
        {
            report.node(&package_path, node, "資源清單的 ID 或路徑重複。");
        }
        if tokens(node.attribute("properties"), "nav") {
            if media != "application/xhtml+xml" {
                report.node(&package_path, node, "導覽必須使用 XHTML。");
            }
            navs.push(target.clone());
        }
        if tokens(node.attribute("properties"), "cover-image")
            && !matches!(media, "image/png" | "image/jpeg")
        {
            report.node(&package_path, node, "封面必須指向圖片資源。");
        }
        if let Some(data) = files.get(&target) {
            match media {
                "application/xhtml+xml" => {
                    if !docs
                        .get(&target)
                        .is_some_and(|d| has(d.root_element(), XHTML, "html"))
                    {
                        report.issue(&target, None, "XHTML 根元素或命名空間無效。");
                    }
                }
                "text/css" => {
                    if std::str::from_utf8(data).is_err() || data.is_empty() {
                        report.issue(&target, None, "CSS 內容為空或不是 UTF-8。");
                    }
                }
                "font/ttf" | "font/otf" | "font/woff" | "font/woff2" => {
                    if crate::book::font_mime(data) != Some(media) {
                        report.issue(&target, None, "字型內容損毀或與媒體類型不符。");
                    }
                }
                "image/png" | "image/jpeg" => {
                    let format = if media == "image/png" {
                        image::ImageFormat::Png
                    } else {
                        image::ImageFormat::Jpeg
                    };
                    let mut reader = image::ImageReader::with_format(Cursor::new(data), format);
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(16384);
                    limits.max_image_height = Some(16384);
                    limits.max_alloc = Some(64 * 1024 * 1024);
                    reader.limits(limits);
                    if reader.decode().is_err() {
                        report.issue(&target, None, "圖片內容損毀或與媒體類型不符。");
                    }
                }
                _ => report.node(
                    &package_path,
                    node,
                    format!("目前格式檢查不支援媒體類型：{media}"),
                ),
            }
        }
    }
    if navs.len() != 1 {
        report.node(&package_path, root, "必須有且只有一份導覽文件。");
    }
    let mut spine_count = 0;
    for node in root.descendants().filter(|n| has(*n, OPF, "itemref")) {
        spine_count += 1;
        if !node
            .attribute("idref")
            .and_then(|id| manifest.get(id))
            .is_some_and(|(_, m)| m == "application/xhtml+xml")
        {
            report.node(&package_path, node, "閱讀順序參照不存在或不是 XHTML。");
        }
    }
    if spine_count == 0 {
        report.node(&package_path, root, "閱讀順序不可為空。");
    }
    for path in files.keys() {
        if path != "mimetype"
            && !path.starts_with("META-INF/")
            && path != &package_path
            && !resources.contains_key(path)
        {
            report.issue(path, None, "檔案未列入資源清單。");
        }
    }
    for (path, doc) in &docs {
        if !path.ends_with(".xhtml") {
            continue;
        }
        let root = doc.root_element();
        for name in ["head", "body"] {
            if !root.children().any(|n| has(n, XHTML, name)) {
                report.node(path, root, format!("XHTML 缺少 {name}。"));
            }
        }
        if !root
            .descendants()
            .any(|n| has(n, XHTML, "title") && n.text().is_some_and(|s| !s.trim().is_empty()))
        {
            report.node(path, root, "XHTML 缺少標題。");
        }
        if navs.contains(path) {
            let nav = root
                .descendants()
                .find(|n| has(*n, XHTML, "nav") && tokens(n.attribute((EPUB, "type")), "toc"));
            if !nav.is_some_and(|n| {
                n.children().any(|c| has(c, XHTML, "ol"))
                    && n.descendants()
                        .any(|c| has(c, XHTML, "a") && c.attribute("href").is_some())
            }) {
                report.node(path, root, "導覽缺少有效目錄清單。");
            }
        }
        for node in root.descendants().filter(Node::is_element) {
            let name = node.tag_name().name();
            let inline = matches!(
                name,
                "a" | "strong" | "em" | "span" | "sup" | "ruby" | "rt" | "br" | "img"
            );
            if node.tag_name().namespace() != Some(XHTML) {
                report.node(path, node, "XHTML 元素命名空間無效。");
            }
            if let Some(parent) = node.parent_element() {
                let parent_name = parent.tag_name().name();
                let valid = match parent_name {
                    "html" => matches!(name, "head" | "body"),
                    "head" => matches!(name, "title" | "link" | "meta" | "style"),
                    "p" | "h1" | "h2" | "h3" | "strong" | "em" | "span" | "sup" | "a" | "rt" => {
                        inline
                    }
                    "ul" | "ol" => name == "li",
                    "table" => matches!(name, "thead" | "tbody" | "tfoot" | "caption"),
                    "thead" | "tbody" | "tfoot" => name == "tr",
                    "tr" => matches!(name, "td" | "th"),
                    "img" | "br" | "link" | "meta" | "title" => false,
                    _ => true,
                };
                if !valid {
                    report.node(
                        path,
                        node,
                        format!("XHTML 層級錯誤：{parent_name} 不可包含 {name}。"),
                    );
                }
            }
            if node.attributes().any(|a| a.name().starts_with("on")) {
                report.node(path, node, "不支援事件處理屬性。");
            }
            if matches!(
                node.tag_name().name(),
                "script" | "iframe" | "object" | "embed"
            ) {
                report.node(path, node, "目前書籍格式不支援執行式內容。");
            }
            if has(node, XHTML, "img") && node.attribute("alt").is_none() {
                report.node(path, node, "圖片缺少替代文字。");
            }
            for attr in ["href", "src"] {
                if let Some(uri) = node.attribute(attr) {
                    if attr == "href" && has(node, XHTML, "a") && crate::book::safe_link(uri) {
                        continue;
                    }
                    let (target, anchor) = match resolve(path, uri) {
                        Ok(t) => t,
                        Err(e) => {
                            report.node(path, node, e);
                            continue;
                        }
                    };
                    if !files.contains_key(&target) {
                        report.node(path, node, format!("參照不存在：{target}"));
                        continue;
                    }
                    if !resources.contains_key(&target) {
                        report.node(path, node, format!("參照未列入資源清單：{target}"));
                    }
                    if let Some(anchor) = anchor.filter(|s| !s.is_empty()) {
                        if !ids.get(&target).is_some_and(|set| set.contains(&anchor)) {
                            report.node(path, node, format!("錨點不存在：{target}#{anchor}"));
                        }
                    }
                    if has(node, XHTML, "img")
                        && !resources
                            .get(&target)
                            .is_some_and(|m| matches!(m.as_str(), "image/png" | "image/jpeg"))
                    {
                        report.node(path, node, "圖片參照的媒體類型錯誤。");
                    }
                    if has(node, XHTML, "link")
                        && tokens(node.attribute("rel"), "stylesheet")
                        && resources.get(&target).map(String::as_str) != Some("text/css")
                    {
                        report.node(path, node, "樣式表參照的媒體類型錯誤。");
                    }
                    if has(node, XHTML, "a")
                        && resources.get(&target).map(String::as_str)
                            != Some("application/xhtml+xml")
                    {
                        report.node(path, node, "書內連結必須指向 XHTML。");
                    }
                }
            }
        }
    }
    for (path, data) in &files {
        if !path.ends_with(".css") {
            continue;
        }
        let Ok(text) = std::str::from_utf8(data) else {
            continue;
        };
        let mut parser = cssparser::Parser::new(text);
        let mut urls = vec![];
        if css_urls(&mut parser, &mut urls, 0, false, CssBlock::Packaged).is_err() {
            report.issue(
                path,
                Some(parser.current_source_location().line + 1),
                "CSS 字串、URL 或括號語法錯誤。",
            );
        }
        for (uri, line, font) in urls {
            match resolve(path, &uri) {
                Err(e) => report.issue(path, Some(line), e),
                Ok((target, anchor)) => {
                    if !files.contains_key(&target) {
                        report.issue(path, Some(line), format!("CSS 資源不存在：{target}"));
                    } else if !resources.contains_key(&target) {
                        report.issue(path, Some(line), format!("CSS 資源未列入清單：{target}"));
                    } else if font && !resources[&target].starts_with("font/") {
                        report.issue(
                            path,
                            Some(line),
                            format!("字型參照的媒體類型錯誤：{target}"),
                        );
                    } else if let Some(anchor) = anchor.filter(|s| !s.is_empty()) {
                        if !ids.get(&target).is_some_and(|set| set.contains(&anchor)) {
                            report.issue(
                                path,
                                Some(line),
                                format!("CSS 錨點不存在：{target}#{anchor}"),
                            );
                        }
                    }
                }
            }
        }
    }
    report
}
