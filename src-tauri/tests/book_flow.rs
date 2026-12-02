use frontbook::{book::Book, epub, storage};
use serde_json::json;
use std::io::Read;

#[test]
fn saves_reopens_and_keeps_previous_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("中文書.frontbook");
    let mut book = Book::new();
    book.metadata.title = "第一本書".into();
    storage::save(&path, &book).unwrap();
    book.metadata.title = "修訂書名".into();
    storage::save(&path, &book).unwrap();
    assert_eq!(storage::load(&path).unwrap().metadata.title, "修訂書名");
    assert_eq!(
        storage::load(&path.with_extension("frontbook.bak"))
            .unwrap()
            .metadata
            .title,
        "第一本書"
    );
    book.schema_version = 99;
    assert!(storage::save(&path, &book).is_err());
    assert_eq!(storage::load(&path).unwrap().metadata.title, "修訂書名");
}

#[test]
fn packages_navigation_ruby_and_bidirectional_footnotes() {
    let mut book = Book::new();
    book.metadata.title = "測試書".into();
    book.metadata.author = "測試作者".into();
    book.chapters[0].document = serde_json::from_value(json!({"type":"doc","content":[
        {"type":"heading","attrs":{"id":"h-one","level":1,"toc":true},"content":[{"type":"text","text":"章一"}]},
        {"type":"paragraph","attrs":{"id":"p-one","style":"body"},"content":[
            {"type":"ruby","attrs":{"annotation":"ㄨㄣˊ"},"content":[{"type":"text","text":"文"}]},
            {"type":"footnote","attrs":{"id":"note-one","text":"註腳內容"}}
        ]}
    ]})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    book.chapters[0].document.content.push(sample_table());
    book.chapters[0].document.content.push(serde_json::from_value(json!({"type":"paragraph","attrs":{"id":"empty-inline-p","style":"body"},"content":[{"type":"tcy"},{"type":"ruby","attrs":{"annotation":""}}]})).unwrap());
    let path = dir.path().join("book.epub");
    epub::write(&path, &book).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    let first = archive.by_index(0).unwrap();
    assert_eq!(first.name(), "mimetype");
    assert_eq!(first.compression(), zip::CompressionMethod::Stored);
    drop(first);
    let mut nav = String::new();
    archive
        .by_name("EPUB/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert!(nav.contains("#h-one"));
    let mut chapter = String::new();
    archive
        .by_name("EPUB/text/chapter-001.xhtml")
        .unwrap()
        .read_to_string(&mut chapter)
        .unwrap();
    assert!(chapter.contains("<ruby>"));
    assert!(chapter.contains("<table id=\"table-one\""));
    assert!(chapter.contains("scope=\"col\""));
    assert!(chapter.contains("epub:type=\"noteref\""));
    assert!(chapter.contains("epub:type=\"footnote\""));
    assert!(chapter.contains("#ref-note-one"));
    let checker = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tools/epubcheck-5.4.0/epubcheck.jar");
    let result = std::process::Command::new("java")
        .arg("-Dfile.encoding=UTF-8")
        .arg("-jar")
        .arg(checker)
        .arg(&path)
        .args(["--locale", "en"])
        .output()
        .expect("測試需要 Java 與 EPUBCheck 5.4.0");
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.status.success(), "{report}");
    assert!(report.contains("0 errors / 0 warnings"), "{report}");
}

#[test]
fn rejects_script_links_missing_images_and_duplicate_ids() {
    let mut book = Book::new();
    book.chapters[0].document = serde_json::from_value(json!({"type":"doc","content":[
        {"type":"paragraph","attrs":{"id":"p-one","style":"body"},"content":[
          {"type":"text","text":"不安全","marks":[{"type":"link","attrs":{"href":"javascript:alert(1)"}}]}
        ]}
    ]})).unwrap();
    assert!(book.validate(false).is_err());
    book.chapters[0].document = serde_json::from_value(json!({"type":"doc","content":[
      {"type":"image","attrs":{"id":"image-one","assetId":"missing","alt":"圖","caption":"","width":100}}
    ]})).unwrap();
    assert!(book.validate(false).is_err());
}

#[test]
fn failed_write_does_not_change_existing_project() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("parent");
    std::fs::write(&parent, "原始內容").unwrap();
    assert!(storage::save(&parent.join("book.frontbook"), &Book::new()).is_err());
    assert_eq!(std::fs::read_to_string(parent).unwrap(), "原始內容");
}

#[test]
fn rejects_truncated_image_and_duplicate_node_ids() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let asset = frontbook::book::Asset {
        id: "asset-one".into(),
        name: "bad.png".into(),
        mime: "image/png".into(),
        data: STANDARD.encode(b"\x89PNG\r\n\x1a\n"),
    };
    assert!(asset.bytes().is_err());
    let mut book = Book::new();
    let block = book.chapters[0].document.content[0].clone();
    book.chapters[0].document.content.push(block);
    assert!(book.validate(false).is_err());
}

#[test]
fn excluded_chapter_is_kept_in_spine_but_not_navigation() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    let mut chapter = book.chapters[0].clone();
    chapter.id = "hidden-chapter".into();
    chapter.title = "隱藏章".into();
    chapter.include_in_toc = false;
    chapter.document=serde_json::from_value(json!({"type":"doc","content":[{"type":"paragraph","attrs":{"id":"hidden-p","style":"body"},"content":[{"type":"text","text":"隱藏內容"}]}]})).unwrap();
    book.chapters.push(chapter);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");
    epub::write(&path, &book).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut nav = String::new();
    zip.by_name("EPUB/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert!(!nav.contains("隱藏章"));
    let mut opf = String::new();
    zip.by_name("EPUB/package.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains("idref=\"hidden-chapter\""));
}

#[test]
fn readable_filenames_deduplicated_toc_and_reordered_links() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    let mut second = book.chapters[0].clone();
    second.id = "second".into();
    second.title = "第二章".into();
    second.document = serde_json::from_value(json!({"type":"doc","content":[{"type":"heading","attrs":{"id":"second-heading","level":1,"toc":true},"content":[{"type":"text","text":"第二章"}]}]})).unwrap();
    book.chapters[0].document.content.push(serde_json::from_value(json!({"type":"paragraph","attrs":{"id":"link-p","style":"body"},"content":[{"type":"text","text":"前往下一章","marks":[{"type":"link","attrs":{"href":"chapter:second#second-heading"}}]}]})).unwrap());
    book.chapters.push(second);
    let dir = tempfile::tempdir().unwrap();
    for reordered in [false, true] {
        if reordered {
            book.chapters.swap(0, 1);
        }
        let path = dir.path().join("book.epub");
        epub::write(&path, &book).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        assert!(zip.by_name("EPUB/text/chapter-001.xhtml").is_ok());
        assert!(zip.by_name("EPUB/text/chapter-002.xhtml").is_ok());
        let mut nav = String::new();
        zip.by_name("EPUB/nav.xhtml")
            .unwrap()
            .read_to_string(&mut nav)
            .unwrap();
        assert_eq!(nav.matches(">第一章</a>").count(), 1);
        assert_eq!(nav.matches(">第二章</a>").count(), 1);
        let filename = if reordered {
            "chapter-002.xhtml"
        } else {
            "chapter-001.xhtml"
        };
        let target = if reordered {
            "chapter-001.xhtml"
        } else {
            "chapter-002.xhtml"
        };
        let mut content = String::new();
        zip.by_name(&format!("EPUB/text/{filename}"))
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert!(content.contains(&format!("href=\"{target}#second-heading\"")));
    }
}

#[test]
fn toc_uses_real_heading_hierarchy_instead_of_file_labels() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    book.chapters[0].title = "不應出現在目錄的檔案標籤".into();
    book.chapters[0].document=serde_json::from_value(json!({"type":"doc","content":[
        {"type":"heading","attrs":{"id":"level-one","level":1,"toc":true},"content":[{"type":"text","text":"真正章名"}]},
        {"type":"heading","attrs":{"id":"level-two","level":2,"toc":true},"content":[{"type":"text","text":"第二層"}]},
        {"type":"heading","attrs":{"id":"level-three","level":3,"toc":true},"content":[{"type":"text","text":"第三層"}]}
    ]})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");
    epub::write(&path, &book).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut nav = String::new();
    zip.by_name("EPUB/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert!(!nav.contains("不應出現在目錄"));
    assert_eq!(nav.matches("<ol>").count(), 3);
    assert_eq!(nav.matches(">真正章名</a>").count(), 1);
    assert!(nav.contains("chapter-001.xhtml#level-three"));
}
#[test]
fn empty_heading_toc_is_reported_without_writing_output() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    book.chapters[0].document=serde_json::from_value(json!({"type":"doc","content":[{"type":"paragraph","attrs":{"id":"plain-p","style":"body"}}]})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");
    assert!(epub::write(&path, &book).unwrap_err().contains("H1"));
    assert!(!path.exists());
}

fn sample_table() -> frontbook::book::Node {
    serde_json::from_value(json!({"type":"table","attrs":{"id":"table-one","border":1,"width":80},"content":(0..2).map(|row|json!({"type":"table_row","attrs":{"id":format!("row-{row}")},"content":(0..2).map(|column|json!({"type":"table_cell","attrs":{"id":format!("cell-{row}-{column}"),"header":row==0},"content":[{"type":"paragraph","attrs":{"id":format!("cell-p-{row}-{column}"),"style":"body"},"content":[{"type":"text","text":"儲存格文字","marks":[{"type":"underline"}]}]}]})).collect::<Vec<_>>()})).collect::<Vec<_>>()})).unwrap()
}
#[test]
fn tables_roundtrip_and_reject_irregular_or_oversized_settings() {
    let mut book = Book::new();
    book.chapters[0].document.content.push(sample_table());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("table.frontbook");
    storage::save(&file, &book).unwrap();
    assert_eq!(
        serde_json::to_value(storage::load(&file).unwrap()).unwrap(),
        serde_json::to_value(&book).unwrap()
    );
    let table = book.chapters[0].document.content.last_mut().unwrap();
    table.content[1].content.pop();
    assert!(book.validate(false).is_err());
    book.chapters[0].document.content.pop();
    let mut table = sample_table();
    table.attrs.insert("border".into(), json!(4));
    book.chapters[0].document.content.push(table);
    assert!(book.validate(false).is_err());
}

#[test]
fn paragraph_indent_roundtrips_and_old_books_default_to_zero() {
    let mut book = Book::new();
    let mut legacy = serde_json::to_value(&book).unwrap();
    legacy["styles"]
        .as_object_mut()
        .unwrap()
        .remove("paragraph_indent");
    let old: Book = serde_json::from_value(legacy).unwrap();
    assert_eq!(old.styles.paragraph_indent, 0.0);
    book.styles.paragraph_indent = 2.0;
    assert!(book.validate(false).is_ok());
    assert!(epub::css(&book).contains("text-indent: 2em"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("indent.frontbook");
    storage::save(&path, &book).unwrap();
    assert_eq!(storage::load(&path).unwrap().styles.paragraph_indent, 2.0);
    book.styles.paragraph_indent = 5.0;
    assert!(book.validate(false).is_err());
    book.styles.paragraph_indent = f64::NAN;
    assert!(book.validate(false).is_err());
}

#[test]
fn per_paragraph_indent_is_validated_saved_and_rendered() {
    let mut book = Book::new();
    book.chapters[0].document.content[1]
        .attrs
        .insert("indent".into(), json!(1.5));
    assert!(book.validate(false).is_ok());
    assert!(epub::chapter_xhtml(&book, 0).contains("text-indent:1.5em"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paragraph.frontbook");
    storage::save(&path, &book).unwrap();
    assert_eq!(
        storage::load(&path).unwrap().chapters[0].document.content[1].attrs["indent"],
        json!(1.5)
    );
    for invalid in [json!(-1), json!(5), json!("2")] {
        book.chapters[0].document.content[1]
            .attrs
            .insert("indent".into(), invalid);
        assert!(book.validate(false).is_err());
    }
}

#[test]
fn empty_inline_placeholders_do_not_block_drafts_or_export() {
    let mut book = Book::new();
    book.metadata.author = "測試作者".into();
    book.chapters[0].document.content.push(serde_json::from_value(json!({"type":"paragraph","attrs":{"id":"blank-p","style":"body"},"content":[{"type":"tcy"},{"type":"ruby","attrs":{"annotation":""}},{"type":"text","text":"保留正文"}]})).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("draft.frontbook");
    storage::save(&path, &book).unwrap();
    let loaded = storage::load(&path).unwrap();
    assert_eq!(loaded.chapters[0].document.content.len(), 3);
    assert!(epub::chapter_xhtml(&loaded, 0).contains("保留正文"));
    assert!(!epub::chapter_xhtml(&loaded, 0).contains("<ruby>"));
    assert!(!epub::chapter_xhtml(&loaded, 0).contains("class=\"tcy\""));
    epub::write(&dir.path().join("draft.epub"), &loaded).unwrap();
    let mut invalid = book.clone();
    invalid.chapters[0].document.content[2].content[1]
        .content
        .push(serde_json::from_value(json!({"type":"text","text":"字"})).unwrap());
    assert!(invalid.validate(false).is_err());
    let mut invalid = book;
    invalid.chapters[0].document.content.push(
        serde_json::from_value(json!({"type":"blockquote","attrs":{"id":"empty-quote"}})).unwrap(),
    );
    assert!(invalid.validate(false).is_err());
}
