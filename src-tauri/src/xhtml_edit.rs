use crate::{
    book::{id, safe_link, Book, Mark, Node},
    epub::{chapter_filename, outline},
    epub_import::xml,
};
use roxmltree::Node as Element;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

const EPUB: &str = "http://www.idpf.org/2007/ops";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

fn check(e: Element, allowed: &[&str]) -> Result<(), String> {
    for attr in e.attributes() {
        let key = match (attr.namespace(), attr.name()) {
            (None, name) => name,
            (Some(EPUB), "type") => "epub:type",
            (Some(XML), "lang") => "xml:lang",
            _ => return Err(format!("不支援命名空間屬性「{}」。", attr.name())),
        };
        if !allowed.contains(&key) {
            return Err(format!("<{}> 不支援屬性「{key}」。", e.tag_name().name()));
        }
    }
    Ok(())
}

fn elements<'a>(e: Element<'a, 'a>) -> Result<Vec<Element<'a, 'a>>, String> {
    if e.children()
        .any(|n| n.is_text() && !n.text().unwrap_or("").trim().is_empty())
    {
        return Err(format!("<{}> 內的文字需要段落標籤。", e.tag_name().name()));
    }
    Ok(e.children().filter(Element::is_element).collect())
}

fn plain<'a>(e: Element<'a, 'a>) -> Result<&'a str, String> {
    if e.children().any(|n| !n.is_text()) {
        return Err(format!("<{}> 內只可填寫純文字。", e.tag_name().name()));
    }
    Ok(e.text().unwrap_or(""))
}

fn body<'a>(root: Element<'a, 'a>, book: &Book, index: usize) -> Result<Element<'a, 'a>, String> {
    if root.has_tag_name("body") {
        return Ok(root);
    }
    check(root, &["lang", "xml:lang"])?;
    let error = "請只編輯 <body> 內的內容，章節名稱和語言請由書籍設定變更。";
    let [head, body] = elements(root)?[..] else {
        return Err(error.into());
    };
    let [title, link] = elements(head)?[..] else {
        return Err(error.into());
    };
    check(head, &[])?;
    check(title, &[])?;
    check(link, &["rel", "type", "href"])?;
    if !root.has_tag_name("html")
        || !head.has_tag_name("head")
        || !body.has_tag_name("body")
        || !title.has_tag_name("title")
        || plain(title)? != book.chapters[index].title
        || !link.has_tag_name("link")
        || link.has_children()
        || link.attribute("rel") != Some("stylesheet")
        || link.attribute("type") != Some("text/css")
        || link.attribute("href") != Some("../styles/book.css")
        || root.attribute("lang") != Some(&book.metadata.language)
        || root.attribute((XML, "lang")) != Some(&book.metadata.language)
    {
        return Err(error.into());
    }
    Ok(body)
}

fn node(kind: &str) -> Node {
    Node {
        kind: kind.into(),
        attrs: BTreeMap::new(),
        text: None,
        content: vec![],
        marks: vec![],
    }
}

fn set_style(e: Element, n: &mut Node) -> Result<(), String> {
    for part in e
        .attribute("style")
        .unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let (name, value) = part.split_once(':').ok_or("樣式缺少冒號。")?;
        let value = value.trim();
        let (key, unit) = match name.trim() {
            "text-indent" => ("indent", "em"),
            "font-size" => ("font_size", "px"),
            "line-height" => ("line_height", ""),
            "margin-block-end" => ("spacing", "em"),
            "font-family" => {
                n.attrs.insert("font_family".into(), json!(value));
                continue;
            }
            _ => return Err(format!("不支援行內樣式「{name}」，請改在全書 CSS 編輯。")),
        };
        let number = value
            .strip_suffix(unit)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("請檢查 {name} 的數值及單位。"))?;
        n.attrs.insert(key.into(), json!(number));
    }
    Ok(())
}

struct Chapter<'a> {
    index: usize,
    book: &'a Book,
    toc: HashMap<String, bool>,
    notes: HashMap<String, String>,
}

impl Chapter<'_> {
    fn read_notes(&mut self, section: Element) -> Result<(), String> {
        check(section, &["class", "aria-label"])?;
        if section.attribute("class") != Some("footnotes")
            || section.attribute("aria-label") != Some("註腳")
        {
            return Err("只支援章末註腳區段。".into());
        }
        for aside in elements(section)? {
            check(aside, &["id", "epub:type"])?;
            let id = aside.attribute("id").ok_or("註腳缺少 id。")?;
            let [p] = elements(aside)?[..] else {
                return Err("註腳需要一個段落。".into());
            };
            check(p, &[])?;
            let back = p.last_element_child().ok_or("註腳缺少返回連結。")?;
            check(back, &["href"])?;
            if !aside.has_tag_name("aside")
                || aside.attribute((EPUB, "type")) != Some("footnote")
                || !p.has_tag_name("p")
                || !back.has_tag_name("a")
                || back.attribute("href") != Some(&format!("#ref-{id}"))
                || plain(back)? != "返回本文"
                || p.children().filter(Element::is_element).count() != 1
                || back
                    .next_siblings()
                    .skip(1)
                    .any(|n| !n.text().unwrap_or("").trim().is_empty())
            {
                return Err("請保留註腳和返回連結的結構。".into());
            }
            let text = p.text().unwrap_or("");
            if self
                .notes
                .insert(id.into(), text.strip_suffix(' ').unwrap_or(text).into())
                .is_some()
            {
                return Err("註腳 id 重複。".into());
            }
        }
        Ok(())
    }

    fn href(&self, href: &str) -> Result<String, String> {
        if safe_link(href) {
            return Ok(href.into());
        }
        let (path, anchor) = href.split_at(href.find('#').unwrap_or(href.len()));
        let index = if path.is_empty() && anchor.len() > 1 {
            self.index
        } else {
            (0..self.book.chapters.len())
                .find(|i| path == chapter_filename(*i))
                .ok_or("請使用有效的章節連結、http、https 或 mailto 網址。")?
        };
        Ok(format!("chapter:{}{anchor}", self.book.chapters[index].id))
    }

    fn inlines(
        &mut self,
        e: Element,
        out: &mut Vec<Node>,
        marks: &mut Vec<Mark>,
    ) -> Result<(), String> {
        for child in e.children() {
            let tag = child.tag_name().name();
            let mut n = match tag {
                _ if child.is_text() => {
                    let mut n = node("text");
                    n.text = child.text().map(String::from);
                    n
                }
                "br" if !child.has_children() => {
                    check(child, &[])?;
                    node("hard_break")
                }
                "span" if child.has_attribute("id") && !child.has_children() => {
                    check(child, &["id"])?;
                    let mut n = node("anchor");
                    n.attrs.insert("id".into(), json!(child.attribute("id")));
                    n
                }
                "ruby" => {
                    check(child, &[])?;
                    let rt = child
                        .last_child()
                        .filter(|n| n.has_tag_name("rt"))
                        .ok_or("Ruby 必須以 <rt> 註音結尾。")?;
                    check(rt, &[])?;
                    let mut n = node("ruby");
                    n.attrs.insert("annotation".into(), json!(plain(rt)?));
                    self.inlines(child, &mut n.content, &mut vec![])?;
                    n
                }
                "rt" if e.has_tag_name("ruby") && e.last_child() == Some(child) => continue,
                "span" if child.attribute("class") == Some("tcy") => {
                    check(child, &["class"])?;
                    let mut n = node("tcy");
                    self.inlines(child, &mut n.content, &mut vec![])?;
                    n
                }
                "a" if child.attribute((EPUB, "type")) == Some("noteref") => {
                    check(child, &["href", "id", "epub:type"])?;
                    let id = child
                        .attribute("href")
                        .and_then(|s| s.strip_prefix('#'))
                        .ok_or("請保留註腳的章內連結。")?;
                    let [sup] = elements(child)?[..] else {
                        return Err("請保留註腳編號。".into());
                    };
                    check(sup, &[])?;
                    if !sup.has_tag_name("sup")
                        || plain(sup)?.parse::<usize>().is_err()
                        || child.attribute("id") != Some(&format!("ref-{id}"))
                    {
                        return Err("請保留註腳編號與返回目標。".into());
                    }
                    let mut n = node("footnote");
                    n.attrs.insert("id".into(), json!(id));
                    n.attrs.insert(
                        "text".into(),
                        json!(self.notes.remove(id).ok_or("註腳內容不存在或重複引用。")?),
                    );
                    n
                }
                _ => {
                    let mut attrs = BTreeMap::new();
                    let kind = match tag {
                        "strong" | "b" => {
                            check(child, &[])?;
                            "strong"
                        }
                        "em" | "i" => {
                            check(child, &[])?;
                            "em"
                        }
                        "u" => {
                            check(child, &[])?;
                            "underline"
                        }
                        "span" if child.attribute("class") == Some("underline") => {
                            check(child, &["class"])?;
                            "underline"
                        }
                        "span" if child.has_attribute("style") => {
                            check(child, &["style"])?;
                            let style = child
                                .attribute("style")
                                .unwrap()
                                .trim()
                                .trim_end_matches(';');
                            let (name, value) =
                                style.split_once(':').ok_or("行內字型格式無效。")?;
                            if name.trim() != "font-family" {
                                return Err("span 樣式僅支援 font-family。".into());
                            }
                            attrs.insert("font_family".into(), json!(value.trim()));
                            "fontFamily"
                        }
                        "a" => {
                            check(child, &["href"])?;
                            let href = child.attribute("href").ok_or("連結需要 href。")?;
                            attrs.insert("href".into(), json!(self.href(href)?));
                            "link"
                        }
                        _ => return Err(format!("不支援行內標籤 <{tag}>。")),
                    };
                    if marks.iter().any(|m| m.kind == kind) {
                        return Err(format!("行內標記 <{tag}> 不可重複巢狀。"));
                    }
                    marks.push(Mark {
                        kind: kind.into(),
                        attrs,
                    });
                    self.inlines(child, out, marks)?;
                    marks.pop();
                    continue;
                }
            };
            n.marks.clone_from(marks);
            out.push(n);
        }
        Ok(())
    }

    fn block(&mut self, e: Element) -> Result<Node, String> {
        let tag = e.tag_name().name();
        let (kind, attrs): (_, &[&str]) = match tag {
            "p" => ("paragraph", &["id", "class", "style"]),
            "h1" | "h2" | "h3" => ("heading", &["id", "style"]),
            "blockquote" => ("blockquote", &["id"]),
            "ul" => ("bullet_list", &["id"]),
            "ol" => ("ordered_list", &["id"]),
            "li" => ("list_item", &["id"]),
            "figure" => ("image", &["id", "class"]),
            "table" => ("table", &["id", "class"]),
            "tr" => ("table_row", &["id"]),
            "td" | "th" => ("table_cell", &["id", "scope"]),
            _ => return Err(format!("不支援區塊標籤 <{tag}>。")),
        };
        check(e, attrs)?;
        let mut n = node(kind);
        let key = e.attribute("id").map(String::from).unwrap_or_else(id);
        if kind == "heading" {
            n.attrs
                .insert("level".into(), json!(tag.as_bytes()[1] - b'0'));
            n.attrs.insert(
                "toc".into(),
                json!(self.toc.get(&key).copied().unwrap_or(true)),
            );
        }
        n.attrs.insert("id".into(), json!(key));
        if matches!(kind, "paragraph" | "heading") {
            if kind == "paragraph" {
                n.attrs.insert(
                    "style".into(),
                    json!(e.attribute("class").unwrap_or("body")),
                );
            }
            set_style(e, &mut n)?;
            self.inlines(e, &mut n.content, &mut vec![])?;
            return Ok(n);
        }
        if kind == "table_cell" {
            if e.attribute("scope")
                .is_some_and(|v| tag != "th" || v != "col")
            {
                return Err("僅支援欄表頭。".into());
            }
            n.attrs.insert("header".into(), json!(tag == "th"));
        }
        // ProseMirror 的清單項目、儲存格及引言必須有區塊來容納行內文字。
        if matches!(kind, "list_item" | "table_cell" | "blockquote")
            && !e.children().any(|child| {
                matches!(
                    child.tag_name().name(),
                    "p" | "h1" | "h2" | "h3" | "ul" | "ol" | "blockquote" | "table" | "figure"
                )
            })
        {
            let mut paragraph = node("paragraph");
            paragraph.attrs.insert("id".into(), json!(id()));
            paragraph.attrs.insert("style".into(), json!("body"));
            self.inlines(e, &mut paragraph.content, &mut vec![])?;
            n.content.push(paragraph);
            return Ok(n);
        }
        let mut children = elements(e)?;
        if kind == "image" {
            let [img, ref rest @ ..] = children[..] else {
                return Err("圖片需要 img 標籤。".into());
            };
            check(img, &["src", "alt"])?;
            if !img.has_tag_name("img") || img.has_children() {
                return Err("圖片需要 img 標籤。".into());
            }
            let src = img
                .attribute("src")
                .and_then(|s| s.strip_prefix("../images/"))
                .ok_or("圖片只能引用書內圖片。")?;
            let asset = self
                .book
                .assets
                .iter()
                .find(|a| a.filename() == src)
                .ok_or("找不到書內圖片。")?;
            let caption = match rest {
                [] => "",
                [cap] if cap.has_tag_name("figcaption") => {
                    check(*cap, &[])?;
                    plain(*cap)?
                }
                _ => return Err("圖片僅支援一則圖說。".into()),
            };
            let width = match e.attribute("class").unwrap_or("w100") {
                "w60" => 60,
                "w100" => 100,
                _ => return Err("圖片僅支援 w60 或 w100。".into()),
            };
            n.attrs.insert("width".into(), json!(width));
            n.attrs.insert("assetId".into(), json!(asset.id));
            n.attrs
                .insert("alt".into(), json!(img.attribute("alt").unwrap_or("")));
            n.attrs.insert("caption".into(), json!(caption));
            return Ok(n);
        }
        if kind == "table" {
            let class = e.attribute("class").unwrap_or("b1 w100");
            let (border, width) = class
                .strip_prefix('b')
                .and_then(|s| s.split_once(" w"))
                .ok_or("表格類別請使用 b1 w100 等格式。")?;
            n.attrs.insert(
                "border".into(),
                json!(border.parse::<u8>().map_err(|_| "表格框線無效。")?),
            );
            n.attrs.insert(
                "width".into(),
                json!(width.parse::<u8>().map_err(|_| "表格寬度無效。")?),
            );
            if let [rows] = children[..] {
                if rows.has_tag_name("tbody") {
                    check(rows, &[])?;
                    children = elements(rows)?;
                }
            }
        }
        for child in children {
            n.content.push(self.block(child)?);
        }
        if kind == "list_item" && n.content.first().is_none_or(|n| n.kind != "paragraph") {
            return Err("清單項目須以段落開頭。".into());
        }
        Ok(n)
    }
}

pub fn parse(book: &Book, index: usize, source: &str) -> Result<Node, String> {
    let chapter = book.chapters.get(index).ok_or("章節不存在。")?;
    let source = source.trim();
    let wrapped;
    let input = if ["<?xml", "<!DOCTYPE", "<html", "<body"]
        .iter()
        .any(|p| source.starts_with(p))
    {
        source
    } else {
        wrapped = format!(r#"<body xmlns:epub="{EPUB}">{source}</body>"#);
        &wrapped
    };
    let normalized = xml::text(input.as_bytes())?;
    let doc = xml::parse(&normalized)?;
    for e in doc.descendants() {
        if e.is_comment() || e.is_pi() {
            return Err("請移除無法儲存的 XML 註解或處理指令。".into());
        }
        if e.tag_name()
            .namespace()
            .is_some_and(|ns| ns != "http://www.w3.org/1999/xhtml")
        {
            return Err("只支援 XHTML 元素。".into());
        }
        if e.ancestors().nth(36).is_some() {
            return Err("章節巢狀層級過深。".into());
        }
    }
    let body = body(doc.root_element(), book, index)?;
    check(body, &[])?;
    let mut ctx = Chapter {
        book,
        index,
        notes: HashMap::new(),
        toc: outline(&chapter.document)
            .into_iter()
            .map(|item| (item.id, item.included))
            .collect(),
    };
    let mut blocks = elements(body)?;
    if let Some(section) = blocks.last().filter(|n| n.has_tag_name("section")) {
        ctx.read_notes(*section)?;
        blocks.pop();
    }
    let mut document = node("doc");
    if blocks.is_empty() {
        return Err("章節至少需要一個段落，可使用 <p></p>。".into());
    }
    for e in blocks {
        document.content.push(ctx.block(e)?);
    }
    if !ctx.notes.is_empty() {
        return Err("註腳缺少對應的正文引用。".into());
    }
    Ok(document)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{book::Asset, epub::chapter_xhtml};
    use base64::{engine::general_purpose::STANDARD, Engine};

    #[test]
    fn chapter_round_trip() {
        let mut book = Book::new();
        book.assets.push(Asset {
            id: "pic".into(),
            name: "圖".into(),
            mime: "image/png".into(),
            data: STANDARD.encode(include_bytes!("../icons/icon.png")),
        });
        let source = r##"<h2 id="h">章名</h2>
        <p class="intro body" style="text-indent:1em;font-size:22px;line-height:1.5;margin-block-end:2em;font-family:&quot;字型 A&quot;, serif"> 甲  <strong><em>乙</em></strong> <u>丙</u><br /><span style="font-family:serif">文</span><span id="here"></span><a href="#here">連結</a><ruby>文<rt>音</rt></ruby><span class="tcy">12</span><a epub:type="noteref" id="ref-n" href="#n"><sup>1</sup></a></p>
        <blockquote><p>引用</p></blockquote>
        <ul><li><p>清單</p></li></ul>
        <table class="b2 w80"><tbody><tr><th scope="col"><p>表</p></th></tr></tbody></table>
        <figure class="w60"><img src="../images/pic.png" alt="替代" /><figcaption>圖說</figcaption></figure>
        <section class="footnotes" aria-label="註腳"><aside epub:type="footnote" id="n"><p>註解  <a href="#ref-n">返回本文</a></p></aside></section>"##;
        let mut doc = parse(&book, 0, source).unwrap();
        doc.content[0].attrs.insert("toc".into(), json!(false));
        book.chapters[0].document = doc;
        book.validate(false).unwrap();
        let src = chapter_xhtml(&book, 0);
        assert!(src.contains(" 甲  <strong><em>乙</em></strong> "));
        let edited = src.replace("章名", "新章名");
        book.chapters[0].document = parse(&book, 0, &edited).unwrap();
        book.validate(false).unwrap();
        assert_eq!(chapter_xhtml(&book, 0), edited);
        assert!(!outline(&book.chapters[0].document)[0].included);
    }

    #[test]
    fn simple_html_inserts_paragraphs_and_ids() {
        let mut book = Book::new();
        let source = "<ol><li>文字<b>加粗</b></li></ol><table><tr><td>內容</td></tr></table><blockquote>引文</blockquote><p></p>";
        book.chapters[0].document = parse(&book, 0, source).unwrap();
        book.validate(false).unwrap();
        let result = chapter_xhtml(&book, 0);
        assert!(result.contains("文字<strong>加粗</strong></p></li>"));
        assert!(result.contains("內容</p></td>"));
        assert!(result.contains("引文</p></blockquote>"));
    }

    #[test]
    fn invalid_source_does_not_replace_content() {
        let book = Book::new();
        let src = chapter_xhtml(&book, 0);
        for bad in [
            "",
            &format!(
                "{}<p>深</p>{}",
                "<blockquote>".repeat(40),
                "</blockquote>".repeat(40)
            ),
            "<p>不完整",
            "<p onclick='alert(1)'>事件</p>",
            "<script>危險</script>",
            "<p><a href='javascript:alert(1)'>連結</a></p>",
            "<figure><img src='https://example.org/pic.png' /></figure>",
            "<!DOCTYPE body [<!ENTITY test '字'>]><body><p>&test;</p></body>",
            "<p style='background:red'>不支援樣式</p>",
            "<p><ruby>缺少註音</ruby></p>",
            &src.replace("<title>第一章", "<title>已變更"),
        ] {
            assert!(parse(&book, 0, bad).is_err(), "{bad}");
        }
        assert_eq!(src, chapter_xhtml(&book, 0));
    }
}
