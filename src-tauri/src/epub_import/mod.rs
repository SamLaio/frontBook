mod content;
mod styles;
pub(crate) mod xml;
use crate::{
    book::{
        font_mime, id, Asset, Book, Chapter, EmbeddedFont, ImportInfo, ImportIssue, TocEntry,
        MAX_FONTS_BYTES,
    },
    epub_container::{read_zip, resolve},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use roxmltree::Node;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
};
pub use xml::text as source_xml;

pub(crate) fn book_vertical(book: &Book) -> bool {
    let Some(css) = &book.custom_css else {
        return book.vertical;
    };
    let mut rules = styles::Styles::default();
    rules.add(css, None);
    let doc = roxmltree::Document::parse("<html><body/></html>").expect("內建章節結構");
    let mut style = styles::Computed {
        vertical: book.vertical,
        ..Default::default()
    };
    for node in doc.descendants().filter(Node::is_element) {
        style = rules.apply(node, &style);
    }
    if style.unsupported_direction {
        book.vertical
    } else {
        style.vertical
    }
}

#[derive(Debug)]
pub struct Analysis {
    pub book: Option<Book>,
    pub roots: Vec<String>,
    pub issues: Vec<ImportIssue>,
}
const MAX_ISSUES: usize = 2000;

pub(crate) fn issue(
    issues: &mut Vec<ImportIssue>,
    path: &str,
    node: Option<Node>,
    message: impl Into<String>,
    blocking: bool,
) {
    if issues.len() >= MAX_ISSUES {
        if !blocking || issues.iter().any(|i| i.blocking) {
            return;
        }
        issues.pop();
    }
    issues.push(ImportIssue {
        path: path.into(),
        line: node.map(|n| n.document().text_pos_at(n.range().start).row),
        message: message.into(),
        blocking,
    });
}

#[test]
fn full_report_keeps_first_blocking_issue_with_location() {
    let mut issues = Vec::new();
    for _ in 0..2000 {
        issue(&mut issues, "style.css", None, "樣式差異", false);
    }
    let doc = roxmltree::Document::parse("\n<p/>").unwrap();
    issue(
        &mut issues,
        "a.xhtml",
        Some(doc.root_element()),
        "缺圖",
        true,
    );
    issue(&mut issues, "b.xhtml", None, "其他錯誤", true);
    assert_eq!(issues.len(), 2000);
    let first = &issues[1999];
    assert!(first.blocking);
    assert_eq!(first.path, "a.xhtml");
    assert_eq!(first.line, Some(2));
    assert_eq!(first.message, "缺圖");
}

fn text(node: Node) -> String {
    node.descendants()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .collect::<String>()
}
fn local(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

fn standalone_page(body: Node) -> Option<&'static str> {
    let page_kind = |node: Node| {
        let types = node.attribute(("http://www.idpf.org/2007/ops", "type"));
        types
            .into_iter()
            .chain(node.attribute("class"))
            .flat_map(str::split_ascii_whitespace)
            .find_map(|token| match token {
                "titlepage" | "title-page" | "tittlepage" => Some("書名頁"),
                "copyright-page" | "copyrightpage" | "copyright" => Some("版權頁"),
                _ => None,
            })
    };
    if let Some(kind) = page_kind(body) {
        return Some(kind);
    }
    let mut children = body.children().filter(|n| {
        n.is_element() || (n.is_text() && n.text().is_some_and(|s| !s.trim().is_empty()))
    });
    let page = children.next()?;
    if children.next().is_some()
        || !matches!(
            page.tag_name().name(),
            "div" | "section" | "article" | "main"
        )
    {
        return None;
    }
    page_kind(page)
}

fn load_xml(files: &BTreeMap<String, Vec<u8>>, path: &str) -> Result<String, String> {
    xml::text(
        files
            .get(path)
            .ok_or_else(|| format!("來源檔案不存在：{path}"))?,
    )
    .map_err(|e| format!("{path}：{e}"))
}
#[derive(Clone)]
struct Item {
    id: String,
    path: String,
    media: String,
    properties: String,
}
fn target(
    uri: &str,
    source: &str,
    chapters: &HashMap<String, String>,
    anchors: &HashMap<(String, String), String>,
) -> Result<(String, Option<String>), String> {
    let (path, anchor) = resolve(source, uri)?;
    let chapter = chapters
        .get(&path)
        .ok_or_else(|| format!("引用章節不存在：{path}"))?
        .clone();
    let anchor = match anchor.filter(|a| !a.is_empty()) {
        None => None,
        Some(a) => Some(
            anchors
                .get(&(path.clone(), a.clone()))
                .ok_or_else(|| format!("引用錨點不存在：{path}#{a}"))?
                .clone(),
        ),
    };
    Ok((chapter, anchor))
}
fn nav_entries(
    node: Node,
    path: &str,
    ncx: bool,
    chapters: &HashMap<String, String>,
    anchors: &HashMap<(String, String), String>,
    issues: &mut Vec<ImportIssue>,
    depth: usize,
) -> Vec<TocEntry> {
    if depth > 32 {
        issue(issues, path, Some(node), "目錄超過 32 層。", true);
        return vec![];
    }
    let mut result = vec![];
    for entry in node
        .children()
        .filter(|n| local(*n, if ncx { "navPoint" } else { "li" }))
    {
        let link = if ncx {
            entry.children().find(|n| local(*n, "content"))
        } else {
            entry.children().find(|n| local(*n, "a"))
        };
        let label = if ncx {
            entry
                .children()
                .find(|n| local(*n, "navLabel"))
                .map(text)
                .unwrap_or_default()
        } else {
            entry
                .children()
                .find(|n| local(*n, "a") || local(*n, "span"))
                .map(text)
                .unwrap_or_default()
        };
        let children = if ncx {
            nav_entries(entry, path, true, chapters, anchors, issues, depth + 1)
        } else {
            entry
                .children()
                .find(|n| local(*n, "ol"))
                .map(|n| nav_entries(n, path, false, chapters, anchors, issues, depth + 1))
                .unwrap_or_default()
        };
        let resolved = link
            .and_then(|n| n.attribute(if ncx { "src" } else { "href" }))
            .map(|uri| target(uri, path, chapters, anchors));
        let (chapter_id, anchor) = match resolved {
            Some(Ok(t)) => t,
            Some(Err(e)) => {
                issue(issues, path, Some(entry), e, true);
                continue;
            }
            None if !children.is_empty() => (String::new(), None),
            None => {
                issue(issues, path, Some(entry), "目錄項目缺少目標。", true);
                continue;
            }
        };
        if label.trim().is_empty() {
            issue(issues, path, Some(entry), "目錄項目缺少名稱。", true);
            continue;
        }
        result.push(TocEntry {
            label: label.trim().into(),
            chapter_id,
            anchor,
            children,
        });
    }
    result
}
#[derive(Default)]
struct ImportedFonts {
    protected: HashSet<String>,
    seen: HashSet<(String, String, String, String)>,
    bytes: usize,
}
impl ImportedFonts {
    fn collect(
        &mut self,
        rules: &styles::Styles,
        files: &BTreeMap<String, Vec<u8>>,
        book: &mut Book,
        issues: &mut Vec<ImportIssue>,
    ) -> Result<(), String> {
        'face: for (source, descriptors) in &rules.faces {
            let get = |key: &str| {
                descriptors
                    .iter()
                    .rev()
                    .find(|(k, _, _)| k == key)
                    .map(|(_, v, _)| v.as_str())
            };
            let mut font = EmbeddedFont {
                family: get("font-family")
                    .unwrap_or("")
                    .trim_matches(['\'', '"'])
                    .into(),
                weight: get("font-weight").unwrap_or("normal").to_ascii_lowercase(),
                style: get("font-style").unwrap_or("normal").to_ascii_lowercase(),
                mime: String::new(),
                data: String::new(),
            };
            let mut src = cssparser::Parser::new(get("src").unwrap_or(""));
            while !src.is_exhausted() {
                let Ok(uri) = src.expect_url() else { continue };
                let Ok((path, _)) = resolve(source, &uri) else {
                    continue;
                };
                if self.protected.contains(&path) {
                    continue;
                }
                let Some(bytes) = files.get(&path) else {
                    continue;
                };
                let Some(mime) = font_mime(bytes) else {
                    continue;
                };
                font.mime = mime.into();
                if !font.valid_descriptor() {
                    break;
                }
                if !self.seen.insert((
                    path,
                    font.family.clone(),
                    font.weight.clone(),
                    font.style.clone(),
                )) {
                    continue 'face;
                }
                self.bytes += bytes.len();
                if self.bytes > MAX_FONTS_BYTES {
                    return Err("嵌入字型總量超過限制。".into());
                }
                font.data = STANDARD.encode(bytes);
                book.fonts.push(font);
                continue 'face;
            }
            issue(
                issues,
                source,
                None,
                format!(
                    "無法載入嵌入字型「{}」，將使用可用的替代字型。",
                    font.family
                ),
                false,
            );
        }
        Ok(())
    }
}
pub fn analyze(
    bytes: &[u8],
    source_name: &str,
    root_index: Option<usize>,
    cancelled: &AtomicBool,
    progress: &dyn Fn(&str),
) -> Result<Analysis, String> {
    let check = || {
        if cancelled.load(Ordering::Relaxed) {
            Err("已取消匯入。".to_string())
        } else {
            Ok(())
        }
    };
    check()?;
    if bytes.len() > 80 * 1024 * 1024 {
        return Err("來源 EPUB 超過 80 MiB。".into());
    }
    progress("正在讀取 EPUB 封裝");
    let files = read_zip(bytes, false)?;
    check()?;
    let mut issues = vec![];
    if files.get("mimetype").map(Vec::as_slice) != Some(b"application/epub+zip") {
        issue(
            &mut issues,
            "mimetype",
            None,
            "來源 mimetype 缺少或不正確，已依實際封裝辨識。",
            false,
        );
    }
    let container = load_xml(&files, "META-INF/container.xml")?;
    let doc = xml::parse(&container)?;
    let roots = doc
        .descendants()
        .filter(|n| local(*n, "rootfile"))
        .filter_map(|n| n.attribute("full-path"))
        .map(|p| resolve("", p).map(|t| t.0))
        .collect::<Result<Vec<_>, _>>()?;
    if roots.is_empty() {
        return Err("找不到 OPF 根文件。".into());
    }
    if roots.len() > 1 && root_index.is_none() {
        return Ok(Analysis {
            book: None,
            roots,
            issues,
        });
    }
    let index = root_index.unwrap_or(0);
    let package_path = roots.get(index).ok_or("所選版本不存在。")?;
    progress("正在分析 OPF、閱讀順序與目錄");
    let source = load_xml(&files, package_path)?;
    let package = xml::parse(&source)?;
    let root = package.root_element();
    let version = root.attribute("version").unwrap_or("");
    if !matches!(version, "2.0" | "3.0") {
        return Err(format!("不支援 EPUB 版本：{version}"));
    }
    let fixed_layout = root.descendants().any(|n| {
        local(n, "meta")
            && !n.has_attribute("refines")
            && n.attribute("property") == Some("rendition:layout")
            && text(n).trim() == "pre-paginated"
    });
    let mut items = vec![];
    let mut manifest_ids = HashSet::new();
    let mut manifest_paths = HashSet::new();
    for n in root.descendants().filter(|n| local(*n, "item")) {
        let item_id = n.attribute("id").ok_or("資源清單缺少 ID。")?;
        let href = n.attribute("href").ok_or("資源清單缺少路徑。")?;
        let (path, anchor) = resolve(package_path, href)?;
        if anchor.is_some()
            || !manifest_ids.insert(item_id.to_string())
            || !manifest_paths.insert(path.clone())
        {
            return Err("資源清單路徑或 ID 重複。".into());
        }
        let media = n.attribute("media-type").unwrap_or("");
        if !files.contains_key(&path) {
            let font = media.contains("font") || media.contains("opentype");
            issue(
                &mut issues,
                package_path,
                Some(n),
                format!("資源不存在：{path}"),
                !font,
            );
        }
        items.push(Item {
            id: item_id.into(),
            path,
            media: media.into(),
            properties: n.attribute("properties").unwrap_or("").into(),
        });
    }
    let mut fonts = ImportedFonts::default();
    if let Some(data) = files.get("META-INF/encryption.xml") {
        let s = xml::text(data)?;
        let d = xml::parse(&s)?;
        for encrypted in d.descendants().filter(|n| local(*n, "EncryptedData")) {
            let algorithm = encrypted
                .descendants()
                .find(|n| local(*n, "EncryptionMethod"))
                .and_then(|n| n.attribute("Algorithm"))
                .unwrap_or("");
            let uri = encrypted
                .descendants()
                .find(|n| local(*n, "CipherReference"))
                .and_then(|n| n.attribute("URI"))
                .unwrap_or("");
            let target = resolve("", uri)?.0;
            let font = items.iter().any(|i| {
                i.path == target
                    && (i.media.starts_with("font/")
                        || i.media.contains("opentype")
                        || i.media.contains("font"))
            });
            if font
                && matches!(
                    algorithm,
                    "http://www.idpf.org/2008/embedding" | "http://ns.adobe.com/pdf/enc#RC"
                )
            {
                fonts.protected.insert(target);
                issue(
                    &mut issues,
                    "META-INF/encryption.xml",
                    Some(encrypted),
                    "嵌入字型有混淆保護，已改用系統字型。",
                    false,
                );
            } else {
                return Err("書籍包含 DRM／內容加密或未知加密方式，無法匯入。".into());
            }
        }
    }
    let metadata = root
        .children()
        .find(|n| local(*n, "metadata"))
        .ok_or("OPF 缺少書籍資料。")?;
    let get = |name: &str| {
        metadata
            .children()
            .filter(|n| local(*n, name))
            .map(|n| text(n).trim().to_string())
            .collect::<Vec<_>>()
    };
    let mut book = Book::new();
    book.chapters.clear();
    book.metadata.title = get("title")
        .first()
        .cloned()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| source_name.trim_end_matches(".epub").into());
    book.metadata.author = get("creator").join("、");
    book.metadata.language = get("language")
        .first()
        .cloned()
        .unwrap_or_else(|| "und".into());
    book.metadata.publisher = get("publisher").join("、");
    book.metadata.isbn = get("identifier")
        .into_iter()
        .find(|s| s.starts_with("urn:isbn:"))
        .map(|s| s.trim_start_matches("urn:isbn:").to_string())
        .unwrap_or_default();
    book.metadata.translator = metadata
        .children()
        .filter(|n| {
            local(*n, "contributor")
                && (n
                    .attributes()
                    .any(|a| a.name() == "role" && a.value() == "trl")
                    || n.attribute("id").is_some_and(|id| {
                        metadata.children().any(|m| {
                            local(m, "meta")
                                && m.attribute("property") == Some("role")
                                && m.attribute("refines") == Some(format!("#{id}").as_str())
                                && text(m).trim() == "trl"
                        })
                    }))
        })
        .map(text)
        .collect::<Vec<_>>()
        .join("、");
    if book.metadata.isbn.is_empty() {
        book.metadata.isbn = metadata
            .children()
            .find(|n| {
                local(*n, "identifier")
                    && n.attributes()
                        .any(|a| a.name() == "scheme" && a.value().eq_ignore_ascii_case("isbn"))
            })
            .map(text)
            .unwrap_or_default();
    }
    let original_metadata = metadata
        .children()
        .filter(Node::is_element)
        .map(|n| (n.tag_name().name().into(), source[n.range()].to_string()))
        .collect::<Vec<_>>();
    if book.metadata.author.is_empty() {
        issue(
            &mut issues,
            package_path,
            None,
            "缺少作者；可先編輯，匯出前請補填。",
            false,
        );
    }
    let spine = root
        .children()
        .find(|n| local(*n, "spine"))
        .ok_or("OPF 缺少閱讀順序。")?;
    let mut documents: Vec<(String, bool)> = vec![];
    let mut fixed_documents = HashSet::new();
    for itemref in spine.children().filter(|n| local(*n, "itemref")) {
        let item = items
            .iter()
            .find(|i| Some(i.id.as_str()) == itemref.attribute("idref"))
            .ok_or("閱讀順序指向不存在的資源。")?;
        if !matches!(item.media.as_str(), "application/xhtml+xml" | "text/html") {
            return Err(format!("閱讀順序含不支援的內容：{}", item.path));
        }
        if documents.iter().any(|(p, _)| p == &item.path) {
            return Err("閱讀順序重複使用同一文件，暫時無法無損轉換。".into());
        }
        let properties = itemref
            .attribute("properties")
            .unwrap_or("")
            .split_whitespace()
            .collect::<HashSet<_>>();
        let fixed = if properties.contains("rendition:layout-reflowable") {
            false
        } else {
            fixed_layout || properties.contains("rendition:layout-pre-paginated")
        };
        if fixed {
            fixed_documents.insert(item.path.clone());
        }
        documents.push((item.path.clone(), itemref.attribute("linear") != Some("no")));
    }
    if documents.is_empty() {
        return Err("書籍沒有正文文件。".into());
    }
    let nav = items
        .iter()
        .find(|i| i.properties.split_whitespace().any(|p| p == "nav"));
    let ncx = items
        .iter()
        .find(|i| Some(i.id.as_str()) == spine.attribute("toc"))
        .or_else(|| items.iter().find(|i| i.media == "application/x-dtbncx+xml"));
    let nav_item = nav.or(ncx);
    let mut xmls = BTreeMap::new();
    for item in items.iter().filter(|i| {
        matches!(
            i.media.as_str(),
            "application/xhtml+xml" | "text/html" | "application/x-dtbncx+xml"
        )
    }) {
        check()?;
        if files.contains_key(&item.path) {
            xmls.insert(item.path.clone(), load_xml(&files, &item.path)?);
        }
    }
    // 補入原目錄和正文引用的非 spine 文件，包含獨立註腳及附錄。
    let mut queue = documents.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
    if let Some(n) = nav_item {
        queue.push(n.path.clone());
    }
    let mut visited = HashSet::new();
    let mut q = 0;
    while q < queue.len() {
        check()?;
        let path = queue[q].clone();
        q += 1;
        if !visited.insert(path.clone()) {
            continue;
        }
        let Some(s) = xmls.get(&path) else {
            continue;
        };
        let d = xml::parse(s)?;
        for n in d.descendants().filter(Node::is_element) {
            let uri = if local(n, "content") {
                n.attribute("src")
            } else if local(n, "a") {
                n.attribute("href")
            } else {
                None
            };
            let Some(uri) = uri else {
                continue;
            };
            if crate::book::safe_link(uri) {
                continue;
            }
            if uri.contains(':') {
                issue(
                    &mut issues,
                    &path,
                    Some(n),
                    "已移除不安全的連結，但保留連結文字。",
                    false,
                );
                continue;
            }
            let (target, _) = resolve(&path, uri)?;
            if items.iter().any(|i| {
                i.path == target
                    && matches!(i.media.as_str(), "application/xhtml+xml" | "text/html")
            }) {
                if nav.is_some_and(|n| n.path == target) {
                    continue;
                }
                if !documents.iter().any(|(p, _)| p == &target) {
                    documents.push((target.clone(), false));
                    issue(
                        &mut issues,
                        &target,
                        None,
                        "已保留被引用的補充文件。",
                        false,
                    );
                }
                queue.push(target);
            } else {
                issue(
                    &mut issues,
                    &path,
                    Some(n),
                    format!("書內連結目標不存在或不是正文：{target}"),
                    true,
                );
            }
        }
    }
    if documents.len() > 1000 {
        return Err("匯入超過 1000 份內容文件。".into());
    }
    let chapters = documents
        .iter()
        .map(|(p, _)| (p.clone(), id()))
        .collect::<HashMap<_, _>>();
    let mut anchors = HashMap::new();
    for (path, _) in &documents {
        let s = xmls
            .get(path)
            .ok_or_else(|| format!("正文不存在：{path}"))?;
        let d = xml::parse(s)?;
        for n in d.descendants().filter(Node::is_element) {
            if let Some(old) = n.attribute("id").or_else(|| {
                if local(n, "a") {
                    n.attribute("name")
                } else {
                    None
                }
            }) {
                if anchors.insert((path.clone(), old.into()), id()).is_some() {
                    issue(
                        &mut issues,
                        path,
                        Some(n),
                        format!("同一文件的 ID 重複：{old}"),
                        true,
                    );
                }
            }
        }
    }

    let mut note_refs: HashMap<(String, String), Vec<(String, String)>> = HashMap::new();
    for (path, source) in &xmls {
        let d = xml::parse(source)?;
        for n in d.descendants().filter(|n| local(*n, "a")) {
            if let Some(uri) = n.attribute("href") {
                if let Ok((p, Some(a))) = resolve(path, uri) {
                    note_refs
                        .entry((p, a))
                        .or_default()
                        .push((path.clone(), n.attribute("id").unwrap_or("").to_string()));
                }
            }
        }
    }
    let mut notes = HashMap::new();
    for (path, source) in &xmls {
        let d = xml::parse(source)?;
        for n in d.descendants().filter(|n| {
            local(*n, "aside")
                && n.attributes().any(|a| {
                    a.name() == "type" && a.value().split_whitespace().any(|v| v == "footnote")
                })
        }) {
            let Some(old) = n.attribute("id") else {
                continue;
            };
            let key = (path.clone(), old.to_string());
            let Some(refs) = note_refs.get(&key).filter(|r| r.len() == 1) else {
                continue;
            };
            if n.children().filter(Node::is_element).count() != 1
                || n.descendants()
                    .filter(Node::is_element)
                    .any(|n| !matches!(n.tag_name().name(), "aside" | "p" | "a"))
            {
                continue;
            }
            let mut body = String::new();
            let mut valid = true;
            for child in n.descendants().filter(Node::is_text) {
                let parent = child.parent_element().expect("文字父元素");
                if local(parent, "a") {
                    let back = parent.attribute("href").and_then(|u| resolve(path, u).ok());
                    if back
                        .as_ref()
                        .is_some_and(|(p, a)| p == &refs[0].0 && a.as_deref() == Some(&refs[0].1))
                    {
                        continue;
                    }
                    valid = false;
                }
                body.push_str(child.text().unwrap_or(""));
            }
            if valid && !body.trim().is_empty() {
                if let Some(id) = anchors.get(&key) {
                    notes.insert(key, (id.clone(), body.trim().to_string()));
                }
            }
        }
    }
    progress("正在讀取圖片與封面");
    let mut assets = HashMap::new();
    for item in items
        .iter()
        .filter(|i| matches!(i.media.as_str(), "image/png" | "image/jpeg"))
    {
        check()?;
        let Some(data) = files.get(&item.path) else {
            continue;
        };
        if data.len() > 20 * 1024 * 1024 {
            issue(&mut issues, &item.path, None, "圖片超過 20 MiB。", true);
            continue;
        }
        let asset = Asset {
            id: id(),
            name: item.path.rsplit('/').next().unwrap_or("image").into(),
            mime: item.media.clone(),
            data: STANDARD.encode(data),
        };
        if let Err(e) = asset.bytes() {
            issue(&mut issues, &item.path, None, e, true);
            continue;
        }
        assets.insert(item.path.clone(), asset.id.clone());
        book.assets.push(asset);
    }
    let cover_meta = metadata
        .children()
        .find(|n| local(*n, "meta") && n.attribute("name") == Some("cover"))
        .and_then(|n| n.attribute("content"));
    let cover_item = items
        .iter()
        .find(|i| i.properties.split_whitespace().any(|p| p == "cover-image"))
        .or_else(|| items.iter().find(|i| Some(i.id.as_str()) == cover_meta));
    book.cover_id = cover_item.and_then(|i| assets.get(&i.path)).cloned();
    let guide_cover = root
        .descendants()
        .find(|n| local(*n, "reference") && n.attribute("type") == Some("cover"))
        .and_then(|n| n.attribute("href"))
        .and_then(|uri| resolve(package_path, uri).ok())
        .map(|t| t.0);
    if book.cover_id.is_none() {
        if let Some(path) = guide_cover.as_ref() {
            if let Some(s) = xmls.get(path) {
                let d = xml::parse(s)?;
                if let Some(image) = d.descendants().find(|n| local(*n, "img")) {
                    book.cover_id = image
                        .attribute("src")
                        .and_then(|u| resolve(path, u).ok())
                        .and_then(|t| assets.get(&t.0))
                        .cloned();
                }
            }
        }
    }
    if cover_item.is_some() && book.cover_id.is_none() {
        issue(
            &mut issues,
            package_path,
            None,
            "封面圖片不存在或格式不支援。",
            true,
        );
    }
    let mut stored_styles = vec![];
    let mut directions = HashSet::new();
    let mut separate_pages = Vec::new();
    let mut first_style = None;
    for (path, linear) in &documents {
        check()?;
        progress(&format!("正在轉換：{path}"));
        let d = xml::parse(&xmls[path])?;
        let rules = content::document_styles(&d, path, &files, &mut stored_styles, &mut issues);
        fonts.collect(&rules, &files, &mut book, &mut issues)?;
        let body = d
            .descendants()
            .find(|n| local(*n, "body"))
            .ok_or_else(|| format!("{path} 缺少 body。"))?;
        let base = body
            .ancestors()
            .filter(Node::is_element)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .fold(styles::Computed::default(), |c, n| rules.apply(n, &c));
        if first_style.is_none() {
            first_style = Some(base.clone());
        }
        if book.font_family.is_empty() && *linear {
            book.font_family.clone_from(&base.family);
        }
        let mut page_directions = HashSet::new();
        let mut context = content::Context {
            path,
            files: &files,
            chapters: &chapters,
            anchors: &anchors,
            assets: &assets,
            notes: &notes,
            issues: &mut issues,
            rules: &rules,
            directions: &mut page_directions,
            cancelled,
        };
        let nodes = context.blocks(body, &base)?;
        if *linear {
            match (page_directions.len(), standalone_page(body)) {
                (1, Some(kind)) => {
                    separate_pages.push((path, kind, page_directions.contains(&true)))
                }
                _ => directions.extend(page_directions),
            }
        }
        let title = d
            .descendants()
            .find(|n| local(*n, "title"))
            .map(text)
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                nodes
                    .iter()
                    .find(|n| n.kind == "heading")
                    .map(|n| n.plain_text())
            })
            .unwrap_or_else(|| format!("第 {} 章", book.chapters.len() + 1));
        book.chapters.push(Chapter {
            id: chapters[path].clone(),
            title,
            include_in_toc: true,
            document: crate::book::Node {
                kind: "doc".into(),
                attrs: BTreeMap::new(),
                content: nodes,
                text: None,
                marks: vec![],
            },
            linear: *linear,
            cover: guide_cover.as_ref() == Some(path),
        });
    }
    for chapter in &mut book.chapters {
        if !chapter.cover && chapter.document.plain_text().trim().is_empty() {
            let images = chapter
                .document
                .content
                .iter()
                .filter(|n| n.kind == "image")
                .collect::<Vec<_>>();
            if images.len() == 1 && book.cover_id.as_deref() == Some(images[0].attr("assetId")) {
                chapter.cover = true;
            }
        }
    }
    // 固定版面圖片頁可轉成單張圖；文字或多物件組版仍無法無損轉換。
    for ((path, _), chapter) in documents.iter().zip(&book.chapters) {
        if !fixed_documents.contains(path) {
            continue;
        }
        let image_count = chapter
            .document
            .content
            .iter()
            .filter(|n| n.kind == "image")
            .count();
        let image_page = image_count == 1
            && chapter.document.content.iter().all(|n| {
                n.kind == "image"
                    || (n.kind == "paragraph"
                        && n.content.iter().all(|inline| {
                            inline.kind == "anchor"
                                || (inline.kind == "text"
                                    && inline.text.as_deref().unwrap_or("").trim().is_empty())
                        }))
            });
        if !image_page {
            return Err(format!("目前不支援含文字或複合物件的固定版面正文：{path}"));
        }
        issue(
            &mut issues,
            path,
            None,
            "固定版面圖片頁已轉為保留比例的可縮放圖片。",
            false,
        );
    }
    if directions.is_empty() {
        directions.extend(separate_pages.iter().map(|(_, _, vertical)| *vertical));
    }
    if directions.len() > 1 {
        issue(
            &mut issues,
            package_path,
            None,
            "主要正文包含混合橫直排，目前無法完整轉換。",
            true,
        );
    }
    book.vertical = directions.iter().next().copied().unwrap_or(false);
    if !issues.iter().any(|i| i.blocking) {
        let direction = if book.vertical { "直排" } else { "橫排" };
        for (path, kind, vertical) in separate_pages.into_iter().rev() {
            if vertical != book.vertical {
                issues.insert(
                    0,
                    ImportIssue {
                        path: path.clone(),
                        line: None,
                        message: format!("{kind}的書寫方向與正文不同，已依正文轉為{direction}。"),
                        blocking: false,
                    },
                );
            }
        }
        issues.truncate(MAX_ISSUES);
    }
    if let Some(s) = first_style {
        book.styles.font_size = s.font.clamp(10., 48.);
        book.styles.line_height = s.line.clamp(1., 3.);
        book.styles.paragraph_indent = s.indent.clamp(0., 4.);
        book.styles.paragraph_spacing = s.spacing.clamp(0., 4.);
    }
    if let Some(item) = nav_item {
        let d = xml::parse(&xmls[&item.path])?;
        let is_ncx = nav.is_none();
        let nav_root = d.descendants().find(|n| {
            if is_ncx {
                local(*n, "navMap")
            } else {
                local(*n, "nav")
                    && n.attributes().any(|a| {
                        a.name() == "type" && a.value().split_whitespace().any(|s| s == "toc")
                    })
            }
        });
        if let Some(root) = nav_root {
            let list = if is_ncx {
                Some(root)
            } else {
                root.children().find(|n| local(*n, "ol"))
            };
            if let Some(list) = list {
                book.toc = nav_entries(
                    list,
                    &item.path,
                    is_ncx,
                    &chapters,
                    &anchors,
                    &mut issues,
                    0,
                );
            }
        }
    }
    fn nav_order(items: &[TocEntry], book: &Book, out: &mut Vec<usize>) {
        for i in items {
            if let Some(p) = book.chapters.iter().position(|c| c.id == i.chapter_id) {
                out.push(p);
            }
            nav_order(&i.children, book, out);
        }
    }
    let mut order = vec![];
    nav_order(&book.toc, &book, &mut order);
    if order.windows(2).any(|w| w[1] < w[0]) {
        issue(
            &mut issues,
            package_path,
            None,
            "原書目錄與閱讀順序不同；已保留原目錄順序，外部格式驗證可能提示導覽順序警告。",
            false,
        );
    }
    if book.toc.is_empty() {
        issue(
            &mut issues,
            package_path,
            None,
            "沒有可用原目錄，將依 H1–H3 建立目錄；必要時請補上標題。",
            false,
        );
        book.toc_mode = "auto".into();
    } else {
        book.toc_mode = "original".into();
    }
    if !stored_styles.is_empty() {
        issue(
            &mut issues,
            package_path,
            None,
            "原書樣式已正規化為可編輯格式；色彩及複雜版面不保證一致。來源 CSS 已保存為參考資料。",
            false,
        );
    }
    book.import_info = Some(ImportInfo {
        source_name: source_name.into(),
        version: version.into(),
        metadata: original_metadata,
        styles: stored_styles,
        issues: issues.clone(),
    });
    if !issues.iter().any(|i| i.blocking) {
        if let Err(e) = book.validate(false) {
            issue(
                &mut issues,
                package_path,
                None,
                format!("轉換後資料檢查失敗：{e}"),
                true,
            );
        }
        if serde_json::to_vec_pretty(&book)
            .map_err(|e| e.to_string())?
            .len() as u64
            > crate::storage::MAX_PROJECT_BYTES
        {
            issue(
                &mut issues,
                package_path,
                None,
                "轉換後專案超過 80 MB，無法儲存。",
                true,
            );
        }
    }
    if let Some(info) = book.import_info.as_mut() {
        info.issues = issues.clone();
    }
    check()?;
    let book = if issues.iter().any(|i| i.blocking) {
        None
    } else {
        Some(book)
    };
    Ok(Analysis {
        book,
        roots,
        issues,
    })
}
