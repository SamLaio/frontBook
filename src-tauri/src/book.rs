use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub schema_version: u32,
    pub id: String,
    pub metadata: Metadata,
    pub vertical: bool,
    pub styles: Styles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_css: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub font_family: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<EmbeddedFont>,
    pub chapters: Vec<Chapter>,
    pub assets: Vec<Asset>,
    pub cover_id: Option<String>,
    #[serde(default = "default_toc_mode")]
    pub toc_mode: String,
    #[serde(default)]
    pub toc: Vec<TocEntry>,
    #[serde(default)]
    pub import_info: Option<ImportInfo>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TocEntry {
    pub label: String,
    pub chapter_id: String,
    pub anchor: Option<String>,
    #[serde(default)]
    pub children: Vec<TocEntry>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportIssue {
    pub path: String,
    pub line: Option<u32>,
    pub message: String,
    pub blocking: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceStyle {
    pub path: String,
    pub css: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportInfo {
    pub source_name: String,
    pub version: String,
    pub metadata: Vec<(String, String)>,
    pub styles: Vec<SourceStyle>,
    pub issues: Vec<ImportIssue>,
}
fn default_toc_mode() -> String {
    "auto".into()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub title: String,
    pub author: String,
    pub translator: String,
    pub language: String,
    pub publisher: String,
    pub isbn: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Styles {
    pub font_size: f64,
    pub line_height: f64,
    pub paragraph_spacing: f64,
    #[serde(default)]
    pub paragraph_indent: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    #[serde(default = "default_true")]
    pub include_in_toc: bool,
    pub document: Node,
    #[serde(default = "default_true")]
    pub linear: bool,
    #[serde(default)]
    pub cover: bool,
}
fn default_true() -> bool {
    true
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddedFont {
    pub family: String,
    pub weight: String,
    pub style: String,
    pub mime: String,
    pub data: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub data: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, Value>,
}
impl Node {
    pub fn attr(&self, name: &str) -> &str {
        self.attrs.get(name).and_then(Value::as_str).unwrap_or("")
    }
    pub fn plain_text(&self) -> String {
        if let Some(text) = &self.text {
            return text.clone();
        }
        self.content.iter().map(Node::plain_text).collect()
    }
}
pub fn id() -> String {
    format!("id-{}", uuid::Uuid::new_v4())
}
pub fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value.as_bytes()[0].is_ascii_alphabetic()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
pub fn valid_paragraph_class(value: &str) -> bool {
    value.len() <= 256
        && value.split(' ').all(|class| {
            !class.is_empty()
                && !class.starts_with("ProseMirror")
                && class
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        })
}
impl Default for Book {
    fn default() -> Self {
        Self::new()
    }
}
impl Book {
    pub fn new() -> Self {
        let document = serde_json::from_value(json!({"type":"doc","content":[
            {"type":"heading","attrs":{"id":id(),"level":1,"toc":true},"content":[{"type":"text","text":"第一章"}]},
            {"type":"paragraph","attrs":{"id":id(),"style":"body"}}
        ]})).expect("內建文件結構錯誤");
        Self {
            schema_version: 2,
            id: id(),
            metadata: Metadata {
                title: "未命名書籍".into(),
                author: String::new(),
                translator: String::new(),
                language: "zh-TW".into(),
                publisher: String::new(),
                isbn: String::new(),
            },
            vertical: false,
            custom_css: None,
            font_family: String::new(),
            fonts: vec![],
            styles: Styles {
                font_size: 20.0,
                line_height: 1.9,
                paragraph_spacing: 1.0,
                paragraph_indent: 0.0,
            },
            chapters: vec![Chapter {
                id: id(),
                title: "第一章".into(),
                include_in_toc: true,
                document,
                linear: true,
                cover: false,
            }],
            assets: vec![],
            cover_id: None,
            toc_mode: "auto".into(),
            toc: vec![],
            import_info: None,
        }
    }
    pub fn validate(&self, exporting: bool) -> Result<(), String> {
        if let Some(css) = &self.custom_css {
            crate::format_check::validate_css(css)?;
        }
        for text in [
            &self.metadata.title,
            &self.metadata.author,
            &self.metadata.translator,
            &self.metadata.language,
            &self.metadata.publisher,
            &self.metadata.isbn,
        ] {
            if !xml_text(text) {
                return Err("書籍資料含有 XML 不允許的控制字元。".into());
            }
        }
        if !matches!(self.schema_version, 1 | 2) {
            return Err("不支援此專案版本，原檔未被修改。".into());
        }
        if !valid_id(&self.id) {
            return Err("書籍識別碼無效。".into());
        }
        if self.chapters.is_empty() || self.chapters.len() > 1000 {
            return Err("書籍需要 1–1000 個章節。".into());
        }
        if exporting
            && (self.metadata.title.trim().is_empty() || self.metadata.author.trim().is_empty())
        {
            return Err("匯出前請填寫書名與作者。".into());
        }
        if self.metadata.language.is_empty()
            || !self
                .metadata
                .language
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err("請填寫有效的語言代碼，例如 zh-TW。".into());
        }
        if !(10.0..=48.0).contains(&self.styles.font_size)
            || !(1.0..=3.0).contains(&self.styles.line_height)
            || !(0.0..=4.0).contains(&self.styles.paragraph_spacing)
            || !(0.0..=4.0).contains(&self.styles.paragraph_indent)
        {
            return Err("全書樣式數值超出範圍。".into());
        }
        if exporting && self.toc_mode == "auto" && !self.chapters.iter().any(|c| c.include_in_toc) {
            return Err("至少需要一章列入目錄。".into());
        }
        let mut ids = ["nav", "css", "cover-page", "translator", "book-id"]
            .into_iter()
            .map(str::to_string)
            .collect::<HashSet<_>>();
        if !self.font_family.is_empty() && !valid_font_family(&self.font_family) {
            return Err("全書字型名稱無效。".into());
        }
        let mut font_bytes = 0;
        for (index, font) in self.fonts.iter().enumerate() {
            font_bytes += font.bytes()?.len();
            if font_bytes > MAX_FONTS_BYTES {
                return Err("嵌入字型合計不可超過 50 MiB。".into());
            }
            ids.insert(format!("font-{index}"));
        }
        let mut asset_ids = HashSet::new();
        for asset in &self.assets {
            if !valid_id(&asset.id)
                || !asset_ids.insert(asset.id.as_str())
                || !ids.insert(asset.id.clone())
            {
                return Err("圖片識別碼重複或無效。".into());
            }
            asset.bytes()?;
        }
        if let Some(cover) = &self.cover_id {
            if !asset_ids.contains(cover.as_str()) {
                return Err("封面圖片不存在。".into());
            }
        }
        let mut links = vec![];
        for chapter in &self.chapters {
            if !valid_id(&chapter.id) || !ids.insert(chapter.id.clone()) {
                return Err("章節識別碼重複或無效。".into());
            }
            if chapter.title.trim().is_empty() {
                return Err("章節名稱不可為空。".into());
            }
            validate_node(
                &chapter.document,
                "root",
                &mut ids,
                &asset_ids,
                &mut links,
                0,
            )
            .map_err(|error| format!("{}：{}", chapter.title, error))?;
        }
        if !["auto", "original"].contains(&self.toc_mode.as_str()) {
            return Err("未知目錄模式。".into());
        }
        if self.toc_mode == "original" || !self.toc.is_empty() {
            if self.toc.is_empty() {
                return Err("原書目錄不可為空。".into());
            }
            let mut count = 0;
            validate_toc(&self.toc, self, 0, &mut count)?;
        }
        for href in links {
            if let Some(target) = href.strip_prefix("chapter:") {
                let (chapter_id, fragment) = target.split_once('#').unwrap_or((target, ""));
                let Some(chapter) = self.chapters.iter().find(|c| c.id == chapter_id) else {
                    return Err(format!("內部連結的章節不存在：{chapter_id}"));
                };
                if !fragment.is_empty() && !contains_id(&chapter.document, fragment) {
                    return Err(format!("內部連結目標不存在：{fragment}"));
                }
            } else if !safe_link(&href) {
                return Err("連結僅支援 https、http、mailto 或有效章節連結。".into());
            }
        }
        Ok(())
    }
}
fn validate_toc(
    items: &[TocEntry],
    book: &Book,
    depth: usize,
    count: &mut usize,
) -> Result<(), String> {
    if depth > 32 {
        return Err("目錄層級超過限制。".into());
    }
    for item in items {
        *count += 1;
        if *count > 10000 || item.label.trim().is_empty() || !xml_text(&item.label) {
            return Err("目錄名稱或數量無效。".into());
        }
        if item.chapter_id.is_empty() {
            if item.children.is_empty() || item.anchor.is_some() {
                return Err("目錄群組缺少子項目。".into());
            }
            validate_toc(&item.children, book, depth + 1, count)?;
            continue;
        }
        let chapter = book
            .chapters
            .iter()
            .find(|c| c.id == item.chapter_id)
            .ok_or("目錄章節不存在。")?;
        if item
            .anchor
            .as_ref()
            .is_some_and(|a| !contains_id(&chapter.document, a))
        {
            return Err("目錄錨點不存在。".into());
        }
        validate_toc(&item.children, book, depth + 1, count)?;
    }
    Ok(())
}
fn contains_id(node: &Node, id: &str) -> bool {
    node.attr("id") == id || node.content.iter().any(|n| contains_id(n, id))
}
fn xml_text(value: &str) -> bool {
    value.chars().all(|c| {
        matches!(c, '\t' | '\n' | '\r') || (c >= '\u{20}' && c != '\u{fffe}' && c != '\u{ffff}')
    })
}
pub fn safe_link(href: &str) -> bool {
    !href.chars().any(char::is_control)
        && ["https://", "http://", "mailto:"]
            .iter()
            .any(|p| href.starts_with(p) && href.len() > p.len())
}
fn validate_node(
    node: &Node,
    parent: &str,
    ids: &mut HashSet<String>,
    assets: &HashSet<&str>,
    links: &mut Vec<String>,
    depth: usize,
) -> Result<(), String> {
    if node.text.as_ref().is_some_and(|text| !xml_text(text))
        || node
            .attrs
            .values()
            .filter_map(Value::as_str)
            .any(|text| !xml_text(text))
    {
        return Err("內容含有 XML 不允許的控制字元。".into());
    }
    if depth > 24 {
        return Err("文件巢狀層級過深。".into());
    }
    let block = matches!(
        node.kind.as_str(),
        "paragraph" | "heading" | "blockquote" | "bullet_list" | "ordered_list" | "image" | "table"
    );
    let inline = matches!(
        node.kind.as_str(),
        "text" | "ruby" | "tcy" | "footnote" | "hard_break" | "anchor"
    );
    let allowed = match parent {
        "root" => node.kind == "doc",
        "doc" | "blockquote" => block,
        "bullet_list" | "ordered_list" => node.kind == "list_item",
        "list_item" => block,
        "table" => node.kind == "table_row",
        "table_row" => node.kind == "table_cell",
        "table_cell" => node.kind == "paragraph",
        "paragraph" | "heading" => inline,
        "ruby" | "tcy" => node.kind == "text",
        _ => false,
    };
    if !allowed {
        return Err(format!("不支援的節點或層級：{}", node.kind));
    }
    let keys: &[&str] = match node.kind.as_str() {
        "paragraph" => &[
            "id",
            "style",
            "indent",
            "font_family",
            "font_size",
            "line_height",
            "spacing",
        ],
        "heading" => &[
            "id",
            "level",
            "toc",
            "indent",
            "font_family",
            "font_size",
            "line_height",
            "spacing",
        ],
        "anchor" => &["id"],
        "image" => &["id", "assetId", "alt", "caption", "width"],
        "ruby" => &["annotation"],
        "footnote" => &["id", "text"],
        "table" => &["id", "border", "width"],
        "table_cell" => &["id", "header"],
        "table_row" => &["id"],
        "blockquote" | "bullet_list" | "ordered_list" | "list_item" => &["id"],
        _ => &[],
    };
    if node.attrs.keys().any(|key| !keys.contains(&key.as_str())) {
        return Err("節點包含不支援的屬性。".into());
    }
    if node
        .attrs
        .get("font_family")
        .is_some_and(|v| !v.is_null() && !v.as_str().is_some_and(valid_font_family))
    {
        return Err("段落字型名稱無效。".into());
    }
    if block
        || matches!(
            node.kind.as_str(),
            "footnote" | "list_item" | "table_row" | "table_cell" | "anchor"
        )
    {
        let id = node.attr("id");
        if !valid_id(id) || !ids.insert(id.to_owned()) {
            return Err("節點識別碼遺失、重複或無效。".into());
        }
    }
    if node.kind == "table" {
        let columns = node.content.first().map_or(0, |row| row.content.len());
        if !(1..=20).contains(&node.content.len())
            || !(1..=10).contains(&columns)
            || node.content.iter().any(|row| row.content.len() != columns)
            || !matches!(
                node.attrs.get("border").and_then(Value::as_u64),
                Some(0..=3)
            )
            || !matches!(
                node.attrs.get("width").and_then(Value::as_u64),
                Some(60 | 80 | 100)
            )
        {
            return Err("表格必須為 1–20 列、1–10 欄的矩形，並使用有效框線及寬度。".into());
        }
    }
    if node.kind == "table_cell"
        && (!node.attrs.get("header").is_some_and(Value::is_boolean) || node.content.is_empty())
    {
        return Err("儲存格的表頭或內容設定無效。".into());
    }
    if node.kind == "paragraph" && !valid_paragraph_class(node.attr("style")) {
        return Err("段落 class 必須使用字母、數字、底線或連字號，多個名稱以空格分隔。".into());
    }
    if matches!(node.kind.as_str(), "paragraph" | "heading")
        && node.attrs.get("indent").is_some_and(|value| {
            !value.is_null() && !value.as_f64().is_some_and(|n| (0.0..=4.0).contains(&n))
        })
    {
        return Err("段落首行縮排限 0–4 字。".into());
    }
    for (key, min, max) in [
        ("indent", 0.0, 4.0),
        ("font_size", 10.0, 48.0),
        ("line_height", 1.0, 3.0),
        ("spacing", 0.0, 4.0),
    ] {
        if node
            .attrs
            .get(key)
            .is_some_and(|v| !v.is_null() && !v.as_f64().is_some_and(|n| (min..=max).contains(&n)))
        {
            return Err("段落樣式數值無效。".into());
        }
    }
    if node.kind == "heading"
        && (!(1..=3).contains(&node.attrs.get("level").and_then(Value::as_u64).unwrap_or(0))
            || !node.attrs.get("toc").is_some_and(Value::is_boolean))
    {
        return Err("標題層級或目錄設定無效。".into());
    }
    if node.kind == "image" {
        if !node.attrs.get("alt").is_some_and(Value::is_string)
            || !node.attrs.get("caption").is_some_and(Value::is_string)
        {
            return Err("圖片替代文字與圖說格式錯誤。".into());
        }
        if !assets.contains(node.attr("assetId")) {
            return Err("圖片資源不存在。".into());
        }
        if !matches!(
            node.attrs.get("width").and_then(Value::as_u64),
            Some(60 | 100)
        ) {
            return Err("圖片寬度只支援 60% 或 100%。".into());
        }
    }
    if node.kind == "ruby" && !node.content.is_empty() && node.attr("annotation").trim().is_empty()
    {
        return Err("Ruby 註音不可為空。".into());
    }
    if node.kind == "footnote" && node.attr("text").trim().is_empty() {
        return Err("註腳內容不可為空。".into());
    }
    if node.kind == "footnote" && !ids.insert(format!("ref-{}", node.attr("id"))) {
        return Err("註腳返回識別碼重複。".into());
    }
    if node.kind == "text" {
        if node.text.as_ref().is_none_or(String::is_empty) || !node.content.is_empty() {
            return Err("文字節點無效。".into());
        }
    } else if node.text.is_some() {
        return Err("非文字節點不可附帶文字欄位。".into());
    }
    if matches!(
        node.kind.as_str(),
        "doc" | "blockquote" | "bullet_list" | "ordered_list" | "list_item"
    ) && node.content.is_empty()
    {
        return Err(format!("必要的節點內容為空（{}）。", node.kind));
    }
    if matches!(
        node.kind.as_str(),
        "image" | "footnote" | "hard_break" | "anchor"
    ) && !node.content.is_empty()
    {
        return Err("物件節點不可包含子節點。".into());
    }
    if !inline && !node.marks.is_empty() {
        return Err("區塊不可帶有行內標記。".into());
    }
    for mark in &node.marks {
        if mark.kind == "fontFamily" {
            if mark.attrs.len() != 1
                || !mark
                    .attrs
                    .get("font_family")
                    .and_then(Value::as_str)
                    .is_some_and(valid_font_family)
            {
                return Err("行內字型名稱無效。".into());
            }
            continue;
        }
        if !matches!(mark.kind.as_str(), "strong" | "em" | "underline" | "link") {
            return Err("不支援的文字標記。".into());
        }
        if mark.kind == "link" {
            if mark.attrs.len() != 1 {
                return Err("連結屬性無效。".into());
            }
            links.push(
                mark.attrs
                    .get("href")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            );
        } else if !mark.attrs.is_empty() {
            return Err("文字標記屬性無效。".into());
        }
    }
    for child in &node.content {
        validate_node(child, &node.kind, ids, assets, links, depth + 1)?;
    }
    Ok(())
}
pub const MAX_FONT_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_FONTS_BYTES: usize = 50 * 1024 * 1024;

fn font_char(c: char) -> bool {
    c.is_alphanumeric() || " -_.+".contains(c)
}

pub fn valid_font_family(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1024
        && value.split(',').all(|name| {
            let name = name.trim_matches(' ');
            let name = ['"', '\'']
                .into_iter()
                .find_map(|q| name.strip_prefix(q)?.strip_suffix(q))
                .unwrap_or(name);
            !name.trim().is_empty() && name.chars().all(font_char)
        })
}

pub fn font_mime(data: &[u8]) -> Option<&'static str> {
    if data.len() < 12 || data.len() > MAX_FONT_BYTES {
        return None;
    }
    let number =
        |offset: usize| u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
    let (mime, header, record) = match &data[..4] {
        b"\0\x01\0\0" | b"true" => ("font/ttf", 12, 16),
        b"OTTO" => ("font/otf", 12, 16),
        b"wOFF" => ("font/woff", 44, 20),
        b"wOF2" => ("font/woff2", 48, 0),
        _ => return None,
    };
    let web = header != 12;
    if web
        && (data.len() <= header
            || number(8) != data.len()
            || !(12..=MAX_FONTS_BYTES).contains(&number(16)))
    {
        return None;
    }
    let offset = if web { 12 } else { 4 };
    let count = u16::from_be_bytes([data[offset], data[offset + 1]]) as usize;
    let end = header + count * record;
    if count == 0 || end > data.len() {
        return None;
    }
    if record == 0 {
        // WOFF2 使用可變長度目錄，僅檢查最小目錄與壓縮資料範圍。
        return (number(20) > 0 && number(20) <= (data.len() - header).saturating_sub(count))
            .then_some(mime);
    }
    for entry in (header..end).step_by(record) {
        let pos = entry + if web { 4 } else { 8 };
        let start = number(pos);
        if start < end
            || start > data.len()
            || number(pos + 4) > data.len() - start
            || (web && number(pos + 4) > number(pos + 8))
        {
            return None;
        }
    }
    Some(mime)
}

impl EmbeddedFont {
    pub fn valid_descriptor(&self) -> bool {
        self.family.len() <= 1024
            && !self.family.trim().is_empty()
            && self.family.chars().all(font_char)
            && matches!(self.style.as_str(), "normal" | "italic" | "oblique")
            && (matches!(self.weight.as_str(), "normal" | "bold")
                || self
                    .weight
                    .parse::<u16>()
                    .is_ok_and(|n| (1..=1000).contains(&n) && self.weight == n.to_string()))
    }
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        if !self.valid_descriptor() || self.data.len() > MAX_FONT_BYTES.div_ceil(3) * 4 {
            return Err("嵌入字型設定無效或超過 20 MiB。".into());
        }
        let bytes = STANDARD.decode(&self.data).map_err(|_| "字型編碼損毀。")?;
        if font_mime(&bytes) != Some(self.mime.as_str()) {
            return Err("字型內容損毀或與媒體類型不符。".into());
        }
        Ok(bytes)
    }
}

impl Asset {
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        if self.data.len() > 28_000_000 {
            return Err("單張圖片不可超過 20 MB。".into());
        }
        let bytes = STANDARD.decode(&self.data).map_err(|_| "圖片編碼損毀。")?;
        let valid = match self.mime.as_str() {
            "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
            _ => false,
        };
        if !valid {
            return Err("僅支援有效的 PNG／JPEG 圖片。".into());
        }
        let format = if self.mime == "image/png" {
            image::ImageFormat::Png
        } else {
            image::ImageFormat::Jpeg
        };
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(64_000_000);
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        reader.limits(limits);
        reader
            .decode()
            .map_err(|e| format!("圖片無法解碼或超過安全尺寸：{e}"))?;
        Ok(bytes)
    }
    pub fn filename(&self) -> String {
        format!(
            "{}.{}",
            self.id,
            if self.mime == "image/png" {
                "png"
            } else {
                "jpg"
            }
        )
    }
}
