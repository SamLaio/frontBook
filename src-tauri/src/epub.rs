use crate::{
    book::{Book, EmbeddedFont, Node},
    storage,
};
use serde::Serialize;
use std::{
    io::{Cursor, Write},
    path::Path,
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
pub fn css(book: &Book) -> String {
    book.custom_css
        .clone()
        .unwrap_or_else(|| book_css(book, false))
}
fn font_path(index: usize, font: &EmbeddedFont) -> String {
    format!(
        "fonts/font-{index}.{}",
        font.mime.trim_start_matches("font/")
    )
}
pub(crate) fn book_css(book: &Book, inline_fonts: bool) -> String {
    let mut css = include_str!("../templates/book.css")
        .replace(
            "{{FONT_FAMILY}}",
            if book.font_family.is_empty() {
                r#""Noto Serif TC", "Songti TC", "Noto Serif CJK TC", "PMingLiU", serif"#
            } else {
                &book.font_family
            },
        )
        .replace("{{FONT_SIZE}}", &book.styles.font_size.to_string())
        .replace(
            "{{PARAGRAPH_INDENT}}",
            &book.styles.paragraph_indent.to_string(),
        )
        .replace("{{LINE_HEIGHT}}", &book.styles.line_height.to_string())
        .replace(
            "{{PARAGRAPH_SPACING}}",
            &book.styles.paragraph_spacing.to_string(),
        )
        .replace(
            "{{WRITING_MODE}}",
            if book.vertical {
                "vertical-rl"
            } else {
                "horizontal-tb"
            },
        );
    for (index, font) in book.fonts.iter().enumerate() {
        let url = if inline_fonts {
            format!("data:{};base64,{}", font.mime, font.data)
        } else {
            format!("../{}", font_path(index, font))
        };
        css.push_str(&format!("\n@font-face {{ font-family: \"{}\"; font-weight: {}; font-style: {}; src: url(\"{url}\"); }}\n",font.family,font.weight,font.style));
    }
    css
}
fn shell(title: &str, language: &str, body: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><!DOCTYPE html><html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{}\" lang=\"{}\"><head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"../styles/book.css\" /></head><body>{}</body></html>",escape(language),escape(language),escape(title),body)
}
pub fn chapter_filename(index: usize) -> String {
    format!("chapter-{:03}.xhtml", index + 1)
}
fn href(value: &str, book: &Book) -> String {
    if let Some(target) = value.strip_prefix("chapter:") {
        let (id, anchor) = target.split_once('#').unwrap_or((target, ""));
        format!(
            "{}{}",
            chapter_filename(
                book.chapters
                    .iter()
                    .position(|c| c.id == id)
                    .expect("已驗證章節連結")
            ),
            if anchor.is_empty() {
                String::new()
            } else {
                format!("#{anchor}")
            }
        )
    } else {
        value.to_owned()
    }
}
fn paragraph_style(node: &Node) -> String {
    let mut props = [
        ("indent", "text-indent", "em"),
        ("font_size", "font-size", "px"),
        ("line_height", "line-height", ""),
        ("spacing", "margin-block-end", "em"),
    ]
    .iter()
    .filter_map(|(key, css, unit)| {
        node.attrs
            .get(*key)
            .and_then(serde_json::Value::as_f64)
            .map(|n| format!("{css}:{n}{unit}"))
    })
    .collect::<Vec<_>>();
    if !node.attr("font_family").is_empty() {
        props.push(format!("font-family:{}", node.attr("font_family")));
    }
    if props.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", escape(&props.join(";")))
    }
}
fn original_nav(items: &[crate::book::TocEntry], book: &Book) -> String {
    format!(
        "<ol>{}</ol>",
        items
            .iter()
            .map(|item| {
                let label = if item.chapter_id.is_empty() {
                    format!("<span>{}</span>", escape(&item.label))
                } else {
                    format!(
                        "<a href=\"text/{}\">{}</a>",
                        escape(&href(
                            &format!(
                                "chapter:{}{}",
                                item.chapter_id,
                                item.anchor
                                    .as_ref()
                                    .map(|a| format!("#{a}"))
                                    .unwrap_or_default()
                            ),
                            book
                        )),
                        escape(&item.label)
                    )
                };
                format!(
                    "<li>{label}{}</li>",
                    if item.children.is_empty() {
                        String::new()
                    } else {
                        original_nav(&item.children, book)
                    }
                )
            })
            .collect::<String>()
    )
}
fn render(node: &Node, book: &Book, notes: &mut Vec<(String, String)>) -> String {
    // 編輯器允許暫時空白的行內物件；專案保留，輸出不產生無正文的標記。
    if matches!(node.kind.as_str(), "ruby" | "tcy") && node.content.is_empty() {
        return String::new();
    }
    let children = node
        .content
        .iter()
        .map(|n| render(n, book, notes))
        .collect::<String>();
    let id = escape(node.attr("id"));
    let mut output = match node.kind.as_str() {
        "doc" => children,
        "text" => escape(node.text.as_deref().unwrap_or("")),
        "paragraph" => format!(
            "<p id=\"{id}\" class=\"{}\"{}>{children}</p>",
            escape(node.attr("style")),
            paragraph_style(node)
        ),
        "heading" => {
            let level = node.attrs["level"].as_u64().unwrap_or(1);
            format!(
                "<h{level} id=\"{id}\"{}>{children}</h{level}>",
                paragraph_style(node)
            )
        }
        "blockquote" => format!("<blockquote id=\"{id}\">{children}</blockquote>"),
        "bullet_list" => format!("<ul id=\"{id}\">{children}</ul>"),
        "ordered_list" => format!("<ol id=\"{id}\">{children}</ol>"),
        "list_item" => format!("<li id=\"{id}\">{children}</li>"),
        "table" => format!(
            "<table id=\"{id}\" class=\"b{} w{}\"><tbody>{children}</tbody></table>",
            node.attrs["border"], node.attrs["width"]
        ),
        "table_row" => format!("<tr id=\"{id}\">{children}</tr>"),
        "table_cell" => {
            if node
                .attrs
                .get("header")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
            {
                format!("<th id=\"{id}\" scope=\"col\">{children}</th>")
            } else {
                format!("<td id=\"{id}\">{children}</td>")
            }
        }
        "anchor" => format!("<span id=\"{id}\"></span>"),
        "hard_break" => "<br />".into(),
        "ruby" => format!(
            "<ruby>{children}<rt>{}</rt></ruby>",
            escape(node.attr("annotation"))
        ),
        "tcy" => format!("<span class=\"tcy\">{children}</span>"),
        "footnote" => {
            notes.push((id.clone(), escape(node.attr("text"))));
            format!(
                "<a epub:type=\"noteref\" id=\"ref-{id}\" href=\"#{id}\"><sup>{}</sup></a>",
                notes.len()
            )
        }
        "image" => {
            let asset = book
                .assets
                .iter()
                .find(|a| a.id == node.attr("assetId"))
                .expect("已驗證圖片");
            format!("<figure id=\"{id}\" class=\"w{}\"><img src=\"../images/{}\" alt=\"{}\" />{}</figure>",node.attrs["width"].as_u64().unwrap_or(100),asset.filename(),escape(node.attr("alt")),if node.attr("caption").is_empty(){String::new()}else{format!("<figcaption>{}</figcaption>",escape(node.attr("caption")))})
        }
        _ => String::new(),
    };
    for mark in node.marks.iter().rev() {
        output = match mark.kind.as_str() {
            "strong" => format!("<strong>{output}</strong>"),
            "em" => format!("<em>{output}</em>"),
            "underline" => format!("<span class=\"underline\">{output}</span>"),
            "fontFamily" => format!(
                "<span style=\"font-family:{}\">{output}</span>",
                escape(mark.attrs["font_family"].as_str().unwrap_or_default())
            ),
            "link" => format!(
                "<a href=\"{}\">{output}</a>",
                escape(&href(
                    mark.attrs
                        .get("href")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(""),
                    book
                ))
            ),
            _ => output,
        };
    }
    output
}
pub fn chapter_xhtml(book: &Book, index: usize) -> String {
    let chapter = &book.chapters[index];
    let mut notes = vec![];
    let mut body = render(&chapter.document, book, &mut notes);
    if !notes.is_empty() {
        body.push_str("<section class=\"footnotes\" aria-label=\"註腳\">");
        for (id, text) in notes {
            body.push_str(&format!("<aside epub:type=\"footnote\" id=\"{id}\"><p>{text} <a href=\"#ref-{id}\">返回本文</a></p></aside>"));
        }
        body.push_str("</section>");
    }
    shell(&chapter.title, &book.metadata.language, &body)
}
#[derive(Serialize)]
pub struct OutlineItem {
    pub id: String,
    pub label: String,
    pub level: u64,
    pub included: bool,
}
pub fn outline(node: &Node) -> Vec<OutlineItem> {
    let mut items = vec![];
    if node.kind == "heading" {
        items.push(OutlineItem {
            id: node.attr("id").into(),
            label: node.plain_text(),
            level: node
                .attrs
                .get("level")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(1),
            included: node
                .attrs
                .get("toc")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
        });
    }
    for child in &node.content {
        items.extend(outline(child));
    }
    items
}
fn nav_items(items: &[(OutlineItem, String)], index: &mut usize, level: u64) -> String {
    let mut out = String::from("<ol>");
    while *index < items.len() && items[*index].0.level >= level {
        let (item, chapter) = &items[*index];
        out.push_str(&format!(
            "<li><a href=\"text/{chapter}#{}\">{}</a>",
            escape(&item.id),
            escape(&item.label)
        ));
        *index += 1;
        if *index < items.len() && items[*index].0.level > item.level {
            out.push_str(&nav_items(items, index, items[*index].0.level));
        }
        out.push_str("</li>");
    }
    out.push_str("</ol>");
    out
}
pub fn build(book: &Book) -> Result<Vec<u8>, String> {
    book.validate(true)?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    fn entry(
        zip: &mut ZipWriter<Cursor<Vec<u8>>>,
        name: &str,
        data: &[u8],
        stored: bool,
    ) -> Result<(), String> {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(if stored {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            }),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(data).map_err(|e| e.to_string())
    }
    entry(&mut zip, "mimetype", b"application/epub+zip", true)?;
    entry(&mut zip,"META-INF/container.xml",b"<?xml version=\"1.0\"?><container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"EPUB/package.opf\" media-type=\"application/oebps-package+xml\" /></rootfiles></container>",false)?;
    entry(
        &mut zip,
        "EPUB/styles/book.css",
        css(book).as_bytes(),
        false,
    )?;
    let mut manifest=String::from("<item id=\"nav\" href=\"nav.xhtml\" properties=\"nav\" media-type=\"application/xhtml+xml\"/><item id=\"css\" href=\"styles/book.css\" media-type=\"text/css\"/>");
    let mut spine = String::new();
    let mut toc = Vec::new();
    for (index, font) in book.fonts.iter().enumerate() {
        let path = font_path(index, font);
        entry(&mut zip, &format!("EPUB/{path}"), &font.bytes()?, false)?;
        manifest.push_str(&format!(
            "<item id=\"font-{index}\" href=\"{path}\" media-type=\"{}\"/>",
            font.mime
        ));
    }
    for asset in &book.assets {
        entry(
            &mut zip,
            &format!("EPUB/images/{}", asset.filename()),
            &asset.bytes()?,
            false,
        )?;
        manifest.push_str(&format!(
            "<item id=\"{}\" href=\"images/{}\" media-type=\"{}\" {}/>",
            asset.id,
            asset.filename(),
            asset.mime,
            if book.cover_id.as_ref() == Some(&asset.id) {
                "properties=\"cover-image\""
            } else {
                ""
            }
        ));
    }
    if let Some(cover) = book
        .cover_id
        .as_ref()
        .and_then(|id| book.assets.iter().find(|a| &a.id == id))
        .filter(|_| !book.chapters.iter().any(|c| c.cover))
    {
        let body = format!(
            "<section epub:type=\"cover\"><img src=\"../images/{}\" alt=\"{}\" /></section>",
            cover.filename(),
            escape(&book.metadata.title)
        );
        entry(
            &mut zip,
            "EPUB/text/cover.xhtml",
            shell("封面", &book.metadata.language, &body).as_bytes(),
            false,
        )?;
        manifest.push_str("<item id=\"cover-page\" href=\"text/cover.xhtml\" media-type=\"application/xhtml+xml\"/>");
        spine.push_str("<itemref idref=\"cover-page\"/>");
    }
    for (i, chapter) in book.chapters.iter().enumerate() {
        let filename = chapter_filename(i);
        entry(
            &mut zip,
            &format!("EPUB/text/{filename}"),
            chapter_xhtml(book, i).as_bytes(),
            false,
        )?;
        manifest.push_str(&format!(
            "<item id=\"{}\" href=\"text/{filename}\" media-type=\"application/xhtml+xml\"/>",
            chapter.id
        ));
        spine.push_str(&format!(
            "<itemref idref=\"{}\" linear=\"{}\"/>",
            chapter.id,
            if chapter.linear { "yes" } else { "no" }
        ));
        if !chapter.include_in_toc {
            continue;
        }
        toc.extend(
            outline(&chapter.document)
                .into_iter()
                .filter(|h| h.included && !h.label.trim().is_empty())
                .map(|h| (h, filename.clone())),
        );
    }
    if toc.is_empty() && book.toc_mode != "original" {
        return Err("目錄沒有可用的 H1、H2、H3 標題，請先在內文套用標題樣式並列入目錄。".into());
    }
    let mut index = 0;
    let nav = format!(
        "<nav epub:type=\"toc\" id=\"toc\"><h1>目錄</h1>{}</nav>",
        if book.toc_mode == "original" {
            original_nav(&book.toc, book)
        } else {
            nav_items(&toc, &mut index, 1)
        }
    );
    let nav_doc = shell("目錄", &book.metadata.language, &nav)
        .replace("../styles/book.css", "styles/book.css");
    entry(&mut zip, "EPUB/nav.xhtml", nav_doc.as_bytes(), false)?;
    let modified = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .map_err(|e| e.to_string())?
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|e| e.to_string())?;
    let metadata = &book.metadata;
    let extra = format!(
        "{}{}{}",
        if metadata.publisher.is_empty() {
            String::new()
        } else {
            format!(
                "<dc:publisher>{}</dc:publisher>",
                escape(&metadata.publisher)
            )
        },
        if metadata.isbn.is_empty() {
            String::new()
        } else {
            format!(
                "<dc:identifier>urn:isbn:{}</dc:identifier>",
                escape(&metadata.isbn)
            )
        },
        if metadata.translator.is_empty() {
            String::new()
        } else {
            format!("<dc:contributor id=\"translator\">{}</dc:contributor><meta refines=\"#translator\" property=\"role\" scheme=\"marc:relators\">trl</meta>",escape(&metadata.translator))
        }
    );
    let opf=format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"book-id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"book-id\">{}</dc:identifier><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>{}</dc:language><meta property=\"dcterms:modified\">{modified}</meta>{extra}</metadata><manifest>{manifest}</manifest><spine page-progression-direction=\"{}\">{spine}</spine></package>",escape(&book.id),escape(&metadata.title),escape(&metadata.author),escape(&metadata.language),if crate::epub_import::book_vertical(book){"rtl"}else{"ltr"});
    entry(&mut zip, "EPUB/package.opf", opf.as_bytes(), false)?;
    let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
    Ok(bytes)
}
pub fn write(path: &Path, book: &Book) -> Result<(), String> {
    let bytes = build(book)?;
    crate::format_check::validate_epub(&bytes).ensure_valid()?;
    storage::atomic_write(path, &bytes)
}
