use super::{
    issue, local,
    styles::{Computed, Styles},
    target, text, xml,
};
use crate::{
    book::{id, ImportIssue, Mark, Node, SourceStyle},
    epub_container::resolve,
};
use roxmltree::Document;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
};
fn make(kind: &str, attrs: Value, content: Vec<Node>) -> Node {
    Node {
        kind: kind.into(),
        attrs: serde_json::from_value(attrs).expect("內建屬性"),
        content,
        text: None,
        marks: vec![],
    }
}
fn paragraph(style: &Computed) -> Node {
    let mut p = make("paragraph", json!({"id":id(),"style":"body"}), vec![]);
    if !style.family.is_empty() {
        p.attrs.insert("font_family".into(), json!(style.family));
    }
    p
}
fn plain(text: String, marks: Vec<Mark>) -> Node {
    Node {
        kind: "text".into(),
        attrs: BTreeMap::new(),
        content: vec![],
        text: Some(text),
        marks,
    }
}
fn mark(kind: &str) -> Mark {
    Mark {
        kind: kind.into(),
        attrs: BTreeMap::new(),
    }
}
fn marks(c: &Computed) -> Vec<Mark> {
    let mut m = vec![];
    if c.bold {
        m.push(mark("strong"));
    }
    if c.italic {
        m.push(mark("em"));
    }
    if c.underline {
        m.push(mark("underline"));
    }
    m
}
fn collapse(s: &str) -> String {
    let mut out = String::new();
    let mut white = false;
    for c in s.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r') {
            if !white {
                out.push(' ');
            }
            white = true;
        } else {
            out.push(c);
            white = false;
        }
    }
    out
}
pub fn document_styles(
    doc: &Document,
    path: &str,
    files: &BTreeMap<String, Vec<u8>>,
    stored: &mut Vec<SourceStyle>,
    issues: &mut Vec<ImportIssue>,
) -> Styles {
    fn add_css(
        source: (&str, &str),
        files: &BTreeMap<String, Vec<u8>>,
        rules: &mut Styles,
        stored: &mut Vec<SourceStyle>,
        issues: &mut Vec<ImportIssue>,
        seen: &mut HashSet<String>,
        depth: usize,
    ) {
        let (path, css) = source;
        if depth > 16 || !seen.insert(path.into()) {
            return;
        }
        let first_use = !stored.iter().any(|s| s.path == path);
        if first_use {
            stored.push(SourceStyle {
                path: path.into(),
                css: css.into(),
            });
        }
        let mut parser = cssparser::Parser::new(css);
        while !parser.is_exhausted() {
            let Ok(t) = parser.next().cloned() else {
                break;
            };
            if matches!(t,cssparser::Token::AtKeyword(ref name) if name.eq_ignore_ascii_case("import"))
            {
                let uri = match parser.next().cloned() {
                    Ok(cssparser::Token::QuotedString(s) | cssparser::Token::UnquotedUrl(s)) => {
                        Some(s.to_string())
                    }
                    Ok(cssparser::Token::Function(ref n)) if n.eq_ignore_ascii_case("url") => {
                        parser
                            .parse_nested_block(|p| {
                                p.expect_string()
                                    .map(|s| s.to_string())
                                    .map_err(cssparser::ParseError::<()>::from)
                            })
                            .ok()
                    }
                    _ => None,
                };
                if let Some(uri) = uri {
                    if let Ok((target, _)) = resolve(path, &uri) {
                        if let Some(bytes) = files.get(&target) {
                            if let Ok(text) = std::str::from_utf8(bytes) {
                                add_css(
                                    (&target, text),
                                    files,
                                    rules,
                                    stored,
                                    issues,
                                    seen,
                                    depth + 1,
                                );
                            }
                        } else {
                            issue(
                                issues,
                                path,
                                None,
                                format!("CSS import 不存在：{target}"),
                                true,
                            );
                        }
                    } else {
                        issue(issues, path, None, "外部 CSS import 不會下載。", false);
                    }
                }
            }
        }
        rules.add(css, first_use.then_some(path));
    }
    let mut rules = Styles::default();
    let mut seen = HashSet::new();
    for n in doc.descendants().filter(|n| n.is_element()) {
        if local(n, "link")
            && n.attribute("rel")
                .is_some_and(|s| s.split_whitespace().any(|s| s == "stylesheet"))
        {
            if let Some(uri) = n.attribute("href") {
                match resolve(path, uri) {
                    Ok((target, _)) => {
                        if let Some(data) = files.get(&target) {
                            match std::str::from_utf8(data) {
                                Ok(css) => add_css(
                                    (&target, css),
                                    files,
                                    &mut rules,
                                    stored,
                                    issues,
                                    &mut seen,
                                    0,
                                ),
                                Err(_) => issue(issues, &target, None, "CSS 不是 UTF-8。", true),
                            }
                        } else {
                            issue(issues, path, Some(n), "樣式表不存在。", true)
                        }
                    }
                    Err(_) => issue(
                        issues,
                        path,
                        Some(n),
                        "外部樣式表不會下載，已使用基本樣式。",
                        false,
                    ),
                }
            }
        } else if local(n, "style") {
            let css = text(n);
            add_css(
                (&format!("{path}#style-{}", n.range().start), &css),
                files,
                &mut rules,
                stored,
                issues,
                &mut seen,
                0,
            );
        }
    }
    for warning in &rules.warnings {
        issue(
            issues,
            path,
            None,
            warning.clone(),
            (warning.contains("background") && warning.contains("url("))
                || warning.contains("必要內容"),
        );
    }
    rules
}
pub struct Context<'a> {
    pub path: &'a str,
    pub files: &'a BTreeMap<String, Vec<u8>>,
    pub chapters: &'a HashMap<String, String>,
    pub anchors: &'a HashMap<(String, String), String>,
    pub assets: &'a HashMap<String, String>,
    pub notes: &'a HashMap<(String, String), (String, String)>,
    pub issues: &'a mut Vec<ImportIssue>,
    pub rules: &'a Styles,
    pub directions: &'a mut HashSet<bool>,
    pub cancelled: &'a AtomicBool,
}
impl Context<'_> {
    fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Relaxed) {
            Err("已取消匯入。".into())
        } else {
            Ok(())
        }
    }
    fn mapped(&self, n: roxmltree::Node) -> Option<String> {
        n.attribute("id")
            .or_else(|| {
                if local(n, "a") {
                    n.attribute("name")
                } else {
                    None
                }
            })
            .and_then(|old| self.anchors.get(&(self.path.into(), old.into())))
            .cloned()
    }
    fn anchor(&self, n: roxmltree::Node) -> Vec<Node> {
        self.mapped(n)
            .map(|id| vec![make("anchor", json!({"id":id}), vec![])])
            .unwrap_or_default()
    }
    fn style(&mut self, n: roxmltree::Node, c: &Computed, attrs: &mut BTreeMap<String, Value>) {
        if !c.family.is_empty() {
            attrs.insert("font_family".into(), json!(c.family));
        }
        for (key, value, min, max) in [
            ("font_size", c.font, 10., 48.),
            ("line_height", c.line, 1., 3.),
            ("indent", c.indent, 0., 4.),
            ("spacing", c.spacing, 0., 4.),
        ] {
            if value.is_finite() && (min..=max).contains(&value) {
                attrs.insert(key.into(), json!(value));
            } else {
                issue(
                    self.issues,
                    self.path,
                    Some(n),
                    format!("{key} 超出可編輯範圍，已改用預設值。"),
                    false,
                );
            }
        }
    }
    fn image(&mut self, n: roxmltree::Node, uri: &str, caption: &str) -> Vec<Node> {
        let mut target = match resolve(self.path, uri) {
            Ok(t) => t.0,
            Err(e) => {
                issue(
                    self.issues,
                    self.path,
                    Some(n),
                    format!("圖片無法讀取：{e}"),
                    true,
                );
                return vec![];
            }
        };
        if !self.assets.contains_key(&target) && target.ends_with(".svg") {
            if let Some(data) = self.files.get(&target) {
                if let Ok(source) = xml::text(data) {
                    if let Ok(doc) = xml::parse(&source) {
                        let images = doc
                            .descendants()
                            .filter(|n| local(*n, "image"))
                            .collect::<Vec<_>>();
                        if images.len() == 1
                            && !doc.descendants().any(|n| {
                                matches!(
                                    n.tag_name().name(),
                                    "path" | "text" | "rect" | "circle" | "polygon"
                                )
                            })
                        {
                            if let Some(uri) = images[0].attribute("href").or_else(|| {
                                images[0].attribute(("http://www.w3.org/1999/xlink", "href"))
                            }) {
                                if let Ok((p, _)) = resolve(&target, uri) {
                                    target = p;
                                    issue(
                                        self.issues,
                                        self.path,
                                        Some(n),
                                        "SVG 圖片包裝已轉為一般圖片。",
                                        false,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        let Some(asset) = self.assets.get(&target) else {
            issue(
                self.issues,
                self.path,
                Some(n),
                format!("圖片不存在或格式不支援：{target}"),
                true,
            );
            return vec![];
        };
        vec![make(
            "image",
            json!({"id":self.mapped(n).unwrap_or_else(id),"assetId":asset,"alt":n.attribute("alt").unwrap_or(""),"caption":caption,"width":if n.ancestors().any(|a|a.attribute("class").is_some_and(|c|c.split_whitespace().any(|c|c=="w60"))){60}else{100}}),
            vec![],
        )]
    }
    fn inline(
        &mut self,
        n: roxmltree::Node,
        parent: &Computed,
        inherited: &[Mark],
        depth: usize,
    ) -> Result<Vec<Node>, String> {
        self.check()?;
        if depth > 24 {
            return Err(format!("{}：內容巢狀層級超過限制。", self.path));
        }
        if n.is_text() {
            let s = collapse(n.text().unwrap_or(""));
            return Ok(if s.is_empty() {
                vec![]
            } else {
                vec![plain(s, inherited.to_vec())]
            });
        }
        if !n.is_element() {
            return Ok(vec![]);
        }
        let name = n.tag_name().name();
        if n.attributes().any(|a| a.name().starts_with("on")) {
            issue(
                self.issues,
                self.path,
                Some(n),
                "已移除事件處理屬性，不執行來源程式碼。",
                false,
            );
        }
        let mut c = self.rules.apply(n, parent);
        if matches!(name, "strong" | "b") {
            c.bold = true;
        }
        if matches!(name, "em" | "i") {
            c.italic = true;
        }
        if name == "u" {
            c.underline = true;
        }
        let mut active = marks(&c);
        if c.family != parent.family || inherited.iter().any(|m| m.kind == "fontFamily") {
            let mut font = mark("fontFamily");
            font.attrs.insert("font_family".into(), json!(c.family));
            active.push(font);
        }
        for m in inherited {
            if m.kind == "link" && !active.iter().any(|m| m.kind == "link") {
                active.push(m.clone());
            }
        }
        let mut out = self.anchor(n);
        match name {
            "script" | "style" | "link" | "meta" => {
                issue(
                    self.issues,
                    self.path,
                    Some(n),
                    format!("已移除不執行的 {name} 內容。"),
                    false,
                );
                return Ok(out);
            }
            "audio" | "video" | "math" | "canvas" | "iframe" | "object" | "embed" => {
                issue(
                    self.issues,
                    self.path,
                    Some(n),
                    format!("不支援必要內容：{name}"),
                    true,
                );
                return Ok(out);
            }
            "img" => {
                out.extend(self.image(n, n.attribute("src").unwrap_or(""), ""));
                return Ok(out);
            }
            "br" => {
                out.push(make("hard_break", json!({}), vec![]));
                return Ok(out);
            }
            "a" => {
                if let Some(uri) = n.attribute("href") {
                    if let Ok((path, Some(anchor))) = resolve(self.path, uri) {
                        if let Some((id, value)) = self.notes.get(&(path, anchor)) {
                            out.push(make("footnote", json!({"id":id,"text":value}), vec![]));
                            return Ok(out);
                        }
                    }
                    let href = if crate::book::safe_link(uri) {
                        Some(uri.to_string())
                    } else {
                        match target(uri, self.path, self.chapters, self.anchors) {
                            Ok((chapter, anchor)) => Some(format!(
                                "chapter:{chapter}{}",
                                anchor.map(|a| format!("#{a}")).unwrap_or_default()
                            )),
                            Err(e) => {
                                issue(
                                    self.issues,
                                    self.path,
                                    Some(n),
                                    format!("連結無法轉換：{e}"),
                                    !uri.contains(':'),
                                );
                                None
                            }
                        }
                    };
                    if let Some(href) = href {
                        active.retain(|m| m.kind != "link");
                        active.push(Mark {
                            kind: "link".into(),
                            attrs: serde_json::from_value(json!({"href":href})).expect("連結屬性"),
                        });
                    }
                }
            }
            "ruby" => {
                let annotations = n.children().filter(|n| local(*n, "rt")).collect::<Vec<_>>();
                if annotations.len() != 1 || n.descendants().any(|n| local(n, "rtc")) {
                    issue(
                        self.issues,
                        self.path,
                        Some(n),
                        "複雜 Ruby 無法完整轉換。",
                        true,
                    );
                    return Ok(out);
                }
                let annotation = text(annotations[0]);
                let base = n
                    .children()
                    .filter(|n| !local(*n, "rt") && !local(*n, "rp"))
                    .map(text)
                    .collect::<String>();
                if !base.is_empty() && !annotation.trim().is_empty() {
                    out.push(make(
                        "ruby",
                        json!({"annotation":annotation}),
                        vec![plain(base, active)],
                    ));
                }
                return Ok(out);
            }
            "svg" => {
                let images = n
                    .descendants()
                    .filter(|n| local(*n, "image"))
                    .collect::<Vec<_>>();
                if images.len() == 1
                    && !n.descendants().any(|n| {
                        matches!(
                            n.tag_name().name(),
                            "path" | "text" | "rect" | "circle" | "polygon"
                        )
                    })
                {
                    let image = images[0];
                    let uri = image
                        .attribute("href")
                        .or_else(|| image.attribute(("http://www.w3.org/1999/xlink", "href")))
                        .unwrap_or("");
                    out.extend(self.image(image, uri, ""));
                    issue(
                        self.issues,
                        self.path,
                        Some(n),
                        "SVG 圖片包裝已轉成一般圖片。",
                        false,
                    );
                } else {
                    issue(
                        self.issues,
                        self.path,
                        Some(n),
                        "實際 SVG 向量內容暫不支援。",
                        true,
                    );
                }
                return Ok(out);
            }
            _ => {}
        }
        if c.tcy
            || n.attribute("class")
                .is_some_and(|s| s.split_whitespace().any(|s| s == "tcy"))
        {
            let value = text(n);
            if !value.is_empty() {
                out.push(make("tcy", json!({}), vec![plain(value, active)]));
            }
            return Ok(out);
        }
        for child in n.children() {
            out.extend(self.inline(child, &c, &active, depth + 1)?);
        }
        Ok(out)
    }
    fn wrap(
        &mut self,
        n: roxmltree::Node,
        c: &Computed,
        kind: &str,
        level: u32,
    ) -> Result<Vec<Node>, String> {
        if c.unsupported_direction {
            issue(
                self.issues,
                self.path,
                Some(n),
                "正文含不支援的書寫方向，目前無法完整轉換。",
                true,
            );
        }
        if !text(n).trim().is_empty() && !n.ancestors().any(|n| local(n, "table")) {
            self.directions.insert(c.vertical);
        }
        let mut attrs=serde_json::from_value::<BTreeMap<String,Value>>(if kind=="heading"{json!({"id":self.mapped(n).unwrap_or_else(id),"level":level,"toc":true})}else{json!({"id":self.mapped(n).unwrap_or_else(id),"style":if n.attribute("class").is_some_and(|c|c.split_whitespace().any(|c|c=="poem")){"poem"}else{"body"}})}).expect("段落屬性");
        self.style(n, c, &mut attrs);
        let mut result = vec![];
        let mut content = vec![];
        let active = marks(c);
        for child in n.children() {
            for item in self.inline(child, c, &active, 0)? {
                if item.kind == "image" {
                    // 圖片移成區塊時仍保留外層段落的錨點，供目錄與連結跳轉。
                    if !content.is_empty() || (result.is_empty() && self.mapped(n).is_some()) {
                        result.push(Node {
                            kind: kind.into(),
                            attrs: attrs.clone(),
                            content: std::mem::take(&mut content),
                            text: None,
                            marks: vec![],
                        });
                        attrs.insert("id".into(), json!(id()));
                    }
                    result.push(item);
                } else {
                    content.push(item);
                }
            }
        }
        if !content.is_empty() || result.is_empty() {
            result.push(Node {
                kind: kind.into(),
                attrs,
                content,
                text: None,
                marks: vec![],
            });
        }
        if result.len() > 1 && result.iter().any(|n| n.kind == "image") {
            issue(
                self.issues,
                self.path,
                Some(n),
                "行內圖片已依原位置轉為區塊，保留前後文字順序。",
                false,
            );
        }
        Ok(result)
    }
    pub fn blocks(
        &mut self,
        container: roxmltree::Node,
        parent: &Computed,
    ) -> Result<Vec<Node>, String> {
        self.blocks_at(container, parent, 0)
    }
    fn blocks_at(
        &mut self,
        container: roxmltree::Node,
        parent: &Computed,
        depth: usize,
    ) -> Result<Vec<Node>, String> {
        self.check()?;
        if depth > 20 {
            return Err(format!("{}：區塊巢狀過深。", self.path));
        }
        let mut out = vec![];
        let mut inline = self.anchor(container);
        for n in container.children() {
            self.check()?;
            if n.is_text() && n.text().is_none_or(|s| s.trim().is_empty()) {
                continue;
            }
            let name = if n.is_element() {
                n.tag_name().name()
            } else {
                ""
            };
            let c = if n.is_element() {
                self.rules.apply(n, parent)
            } else {
                parent.clone()
            };
            if name == "aside"
                && n.attribute("id").is_some_and(|id| {
                    self.notes
                        .contains_key(&(self.path.to_string(), id.to_string()))
                })
            {
                continue;
            }
            let is_block = matches!(
                name,
                "p" | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "div"
                    | "section"
                    | "aside"
                    | "header"
                    | "footer"
                    | "article"
                    | "main"
                    | "nav"
                    | "ul"
                    | "ol"
                    | "blockquote"
                    | "table"
                    | "figure"
                    | "pre"
            );
            if is_block && !inline.is_empty() {
                let mut p = paragraph(parent);
                p.content = std::mem::take(&mut inline);
                out.push(p);
            }
            match name {
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" => {
                    let level = name
                        .strip_prefix('h')
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    if level > 3 {
                        issue(
                            self.issues,
                            self.path,
                            Some(n),
                            "H4–H6 已降為 H3，保留原目錄層級。",
                            false,
                        );
                    }
                    out.extend(self.wrap(
                        n,
                        &c,
                        if level > 0 { "heading" } else { "paragraph" },
                        level.min(3),
                    )?);
                }
                "figure" => {
                    let caption = n
                        .children()
                        .find(|c| local(*c, "figcaption"))
                        .map(text)
                        .unwrap_or_default();
                    if let Some(image) = n.descendants().find(|c| local(*c, "img")) {
                        out.extend(self.anchor(n).into_iter().map(|a| {
                            let mut p = paragraph(&c);
                            p.content.push(a);
                            p
                        }));
                        out.extend(self.image(
                            image,
                            image.attribute("src").unwrap_or(""),
                            &caption,
                        ));
                    } else {
                        out.extend(self.blocks_at(n, &c, depth + 1)?);
                    }
                }
                "ul" | "ol" => {
                    let mut children = vec![];
                    for li in n.children().filter(|n| local(*n, "li")) {
                        let item = self.rules.apply(li, &c);
                        let mut blocks = self.blocks_at(li, &item, depth + 1)?;
                        if blocks.first().is_none_or(|n| n.kind != "paragraph") {
                            blocks.insert(0, paragraph(&item));
                        }
                        children.push(make("list_item", json!({"id":id()}), blocks));
                    }
                    if children.is_empty() {
                        issue(
                            self.issues,
                            self.path,
                            Some(n),
                            "空白清單已轉成段落。",
                            false,
                        );
                        out.push(paragraph(&c));
                    } else {
                        out.push(make(
                            if name == "ul" {
                                "bullet_list"
                            } else {
                                "ordered_list"
                            },
                            json!({"id":self.mapped(n).unwrap_or_else(id)}),
                            children,
                        ));
                    }
                }
                "blockquote" => {
                    let children = self.blocks_at(n, &c, depth + 1)?;
                    out.push(make("blockquote", json!({"id":id()}), children));
                }
                "table" => {
                    let rows = n
                        .descendants()
                        .filter(|n| local(*n, "tr"))
                        .collect::<Vec<_>>();
                    let cols = rows
                        .first()
                        .map(|r| {
                            r.children()
                                .filter(|n| local(*n, "td") || local(*n, "th"))
                                .count()
                        })
                        .unwrap_or(0);
                    let simple = (1..=20).contains(&rows.len())
                        && (1..=10).contains(&cols)
                        && !n.descendants().any(|c| {
                            local(c, "table") && c != n
                                || c.attribute("rowspan").is_some_and(|v| v != "1")
                                || c.attribute("colspan").is_some_and(|v| v != "1")
                        })
                        && rows.iter().all(|r| {
                            r.children()
                                .filter(|n| local(*n, "td") || local(*n, "th"))
                                .count()
                                == cols
                        });
                    if simple {
                        let mut built = vec![];
                        for row in rows {
                            let mut cells = vec![];
                            let row_style = self.rules.apply(row, &c);
                            for cell in row
                                .children()
                                .filter(|n| local(*n, "td") || local(*n, "th"))
                            {
                                let cell_style = self.rules.apply(cell, &row_style);
                                let converted = self.blocks_at(cell, &cell_style, depth + 1)?;
                                if converted.iter().any(|n| n.kind != "paragraph") {
                                    issue(
                                        self.issues,
                                        self.path,
                                        Some(cell),
                                        "儲存格含非段落內容，無法無損轉換。",
                                        true,
                                    );
                                }
                                cells.push(make(
                                    "table_cell",
                                    json!({"id":id(),"header":local(cell,"th")}),
                                    converted,
                                ));
                            }
                            built.push(make(
                                "table_row",
                                json!({"id":self.mapped(row).unwrap_or_else(id)}),
                                cells,
                            ));
                        }
                        out.push(make("table",json!({"id":self.mapped(n).unwrap_or_else(id),"border":if n.attribute("class").is_some_and(|s|s.contains("b0")){0}else{1},"width":100}),built));
                    } else {
                        issue(
                            self.issues,
                            self.path,
                            Some(n),
                            "合併／巢狀／超限表格已依行列轉為段落。",
                            false,
                        );
                        for row in rows {
                            let mut p = paragraph(&c);
                            p.content.push(plain(
                                row.children()
                                    .filter(|n| local(*n, "td") || local(*n, "th"))
                                    .map(text)
                                    .collect::<Vec<_>>()
                                    .join("　"),
                                vec![],
                            ));
                            out.push(p);
                        }
                    }
                }
                "div" | "section" | "aside" | "header" | "footer" | "article" | "main" | "nav" => {
                    out.extend(self.blocks_at(n, &c, depth + 1)?);
                }
                _ => {
                    let converted = self.inline(n, parent, &marks(parent), 0)?;
                    for item in converted {
                        if item.kind == "image" {
                            if !inline.is_empty() {
                                let mut p = paragraph(parent);
                                p.content = std::mem::take(&mut inline);
                                out.push(p);
                            }
                            out.push(item);
                        } else {
                            inline.push(item);
                        }
                    }
                }
            }
        }
        if !inline.is_empty() {
            let mut p = paragraph(parent);
            p.content = inline;
            out.push(p);
        }
        if out.is_empty() {
            out.push(paragraph(parent));
        }
        Ok(out)
    }
}
