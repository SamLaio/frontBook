use frontbook::{book::Book, epub, format_check::validate_epub};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};
#[path = "support/font.rs"]
mod fonts;
fn original() -> Vec<(String, Vec<u8>, CompressionMethod)> {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    unpack(&b)
}
fn unpack(b: &Book) -> Vec<(String, Vec<u8>, CompressionMethod)> {
    let bytes = epub::build(b).unwrap();
    let mut z = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let name = f.name().to_string();
            let method = f.compression();
            let mut bytes = vec![];
            f.read_to_end(&mut bytes).unwrap();
            (name, bytes, method)
        })
        .collect()
}
fn pack(entries: Vec<(String, Vec<u8>, CompressionMethod)>) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    for (n, b, c) in entries {
        z.start_file(n, SimpleFileOptions::default().compression_method(c))
            .unwrap();
        z.write_all(&b).unwrap();
    }
    z.finish().unwrap().into_inner()
}
fn changed(file: &str, from: &str, to: &str) -> Vec<u8> {
    let mut files = original();
    let entry = files.iter_mut().find(|f| f.0 == file).unwrap();
    let text = String::from_utf8(entry.1.clone()).unwrap();
    assert!(text.contains(from));
    entry.1 = text.replace(from, to).into_bytes();
    pack(files)
}
fn rejects(bytes: &[u8], message: &str) {
    let r = validate_epub(bytes);
    assert!(!r.is_valid(), "應拒絕 {message}");
    assert!(r.summary().contains(message), "{}", r.summary());
}
#[test]
fn editable_css_round_trip() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    let template = epub::css(&book);
    assert!(serde_json::to_value(&book)
        .unwrap()
        .get("custom_css")
        .is_none());
    book.chapters[0].document.content[1]
        .attrs
        .insert("style".into(), "intro 導言".into());
    let css = format!("{template}\np.intro {{ color: #235; }}\n@media (min-width: 30em) {{ p {{ margin: calc(2em + 1px); }} }}");
    book.custom_css = Some(css.clone());
    let mut loaded: Book = serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
    assert_eq!(epub::css(&loaded), css);
    assert!(epub::chapter_xhtml(&loaded, 0).contains(r#"class="intro 導言""#));
    let files = unpack(&loaded);
    assert_eq!(
        files.iter().find(|f| f.0.ends_with("book.css")).unwrap().1,
        css.as_bytes()
    );
    assert!(validate_epub(&pack(files)).is_valid());
    loaded.custom_css = None;
    assert_eq!(epub::css(&loaded), template);
    for unsafe_class in ["", "ProseMirror", "body\" onclick=\"x", "body;"] {
        loaded.chapters[0].document.content[1]
            .attrs
            .insert("style".into(), unsafe_class.into());
        assert!(loaded.validate(false).is_err());
    }
}
#[test]
fn css_writing_mode_sets_spine_direction() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    for (vertical, css, expected) in [
        (false, "html{writing-mode:vertical-rl}", "rtl"),
        (
            true,
            "html{writing-mode:vertical-rl}body{writing-mode:horizontal-tb}",
            "ltr",
        ),
        (true, "p{writing-mode:horizontal-tb}", "rtl"),
    ] {
        book.vertical = vertical;
        book.custom_css = Some(css.into());
        let files = unpack(&book);
        let opf = &files.iter().find(|f| f.0.ends_with(".opf")).unwrap().1;
        assert!(std::str::from_utf8(opf)
            .unwrap()
            .contains(&format!("page-progression-direction=\"{expected}\"")));
    }
}
#[test]
fn rejects_incomplete_or_unsafe_css() {
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    for css in [
        "",
        "p{color:red",
        "p{color red}",
        "p{color: }",
        "p{color:red;font-size:}",
        "p{color:red font-size:1em}",
        "p{color:red}}",
        "p{color:rgb(1,2,3}",
        "p{color:red}/*",
        "@media print{p{color:blue}",
        "p{content:'</StYle><script>'}",
        "@import 'https://example.com/';",
        r#"@\69mport "other.css";"#,
        "p{background:url(//example.org)}",
        "p{background:url(../images/../x)}",
        r#"body{background:\75rl("https://example.com/")}"#,
        "p{background:image-set('https://example.org' 1x)}",
    ] {
        book.custom_css = Some(css.into());
        assert!(book.validate(false).is_err(), "不應接受 {css}");
        assert!(epub::build(&book).is_err(), "不應匯出 {css}");
    }
}

#[test]
fn embedded_font_round_trip_and_validation() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use frontbook::book::EmbeddedFont;
    let mut book = Book::new();
    book.metadata.author = "作者".into();
    book.font_family = r#""書體 TC", serif"#.into();
    book.fonts.push(EmbeddedFont {
        family: "書體 TC".into(),
        weight: "normal".into(),
        style: "normal".into(),
        mime: "font/ttf".into(),
        data: STANDARD.encode(fonts::font()),
    });
    book.custom_css = Some(epub::css(&book).replace("20px", "22px"));
    let mut book: Book = serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
    let mut files = unpack(&book);
    let get = |path: &str| &files.iter().find(|f| f.0 == path).unwrap().1;
    assert_eq!(*get("EPUB/fonts/font-0.ttf"), fonts::font());
    let css = std::str::from_utf8(get("EPUB/styles/book.css")).unwrap();
    assert!(css.contains(r#"font-family: "書體 TC", serif;"#));
    assert!(css.contains(r#"url("../fonts/font-0.ttf")"#));
    assert!(std::str::from_utf8(get("EPUB/package.opf"))
        .unwrap()
        .contains(r#"href="fonts/font-0.ttf" media-type="font/ttf""#));
    let report = validate_epub(&pack(files.clone()));
    assert!(report.is_valid(), "{}", report.summary());
    files
        .iter_mut()
        .find(|f| f.0.ends_with(".ttf"))
        .unwrap()
        .1
        .truncate(29);
    rejects(&pack(files), "字型內容損毀");
    book.fonts[0].family = "字型\";src:url(//invalid)".into();
    assert!(book.validate(false).is_err());
    book.fonts.clear();
    book.font_family = "serif; color:red".into();
    assert!(book.validate(false).is_err());
    book.font_family.clear();
    book.chapters[0].document.content[0]
        .attrs
        .insert("font_family".into(), "</style>".into());
    assert!(book.validate(false).is_err());
}
#[test]
fn rejects_invalid_font_containers_and_references() {
    use frontbook::book::font_mime;
    let mut otf = fonts::font();
    otf[..4].copy_from_slice(b"OTTO");
    assert_eq!(font_mime(&otf), Some("font/otf"));
    for magic in [b"wOFF", b"wOF2"] {
        let mut data = vec![0; 68];
        data[..4].copy_from_slice(magic);
        data[5] = 1;
        data[11] = 68;
        data[13] = 1;
        data[19] = 32;
        data[23] = 4;
        data[51] = 64;
        data[55] = 4;
        data[59] = 4;
        assert_eq!(
            font_mime(&data),
            Some(if magic == b"wOFF" {
                "font/woff"
            } else {
                "font/woff2"
            })
        );
        for i in 0..data.len() {
            assert_eq!(font_mime(&data[..i]), None);
        }
    }
    rejects(
        &changed(
            "EPUB/styles/book.css",
            "body {",
            r#"@font-face { font-family: x; src: url("../nav.xhtml") } body {"#,
        ),
        "字型參照的媒體類型錯誤",
    );
}
#[test]
fn accepts_generated_book() {
    let r = validate_epub(&pack(original()));
    assert!(r.is_valid(), "{}", r.summary());
    assert!(r.files_checked >= 5);
}
#[test]
fn rejects_bad_zip_and_mimetype() {
    rejects(b"no zip", "ZIP");
    let mut e = original();
    e.swap(0, 1);
    rejects(&pack(e), "mimetype");
    let mut e = original();
    e[0].2 = CompressionMethod::Deflated;
    rejects(&pack(e), "mimetype");
    rejects(
        &changed("mimetype", "application/epub+zip", "bad"),
        "mimetype",
    );
}
#[test]
fn rejects_unsafe_archive_paths() {
    let mut e = original();
    e.push(("../escape.txt".into(), vec![], CompressionMethod::Stored));
    rejects(&pack(e), "路徑");
}
#[test]
fn rejects_missing_package_and_invalid_xml() {
    rejects(
        &changed(
            "META-INF/container.xml",
            "EPUB/package.opf",
            "EPUB/missing.opf",
        ),
        "不存在",
    );
    rejects(
        &changed("EPUB/text/chapter-001.xhtml", "</html>", "</bad>"),
        "XML",
    );
}
#[test]
fn rejects_opf_errors() {
    for (from, to, msg) in [
        ("idref=\"", "idref=\"missing-", "閱讀順序"),
        ("properties=\"nav\"", "properties=\"\"", "導覽"),
        (
            "<dc:title>未命名書籍</dc:title>",
            "<dc:title></dc:title>",
            "書名",
        ),
        (
            "unique-identifier=\"book-id\"",
            "unique-identifier=\"missing\"",
            "識別碼",
        ),
    ] {
        rejects(&changed("EPUB/package.opf", from, to), msg);
    }
}
#[test]
fn rejects_duplicate_ids_and_missing_resources() {
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "</body>",
            "<p id=\"dup\"/><p id=\"dup\"/></body>",
        ),
        "重複",
    );
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "../styles/book.css",
            "../styles/missing.css",
        ),
        "不存在",
    );
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "</body>",
            "<img src=\"missing.png\" alt=\"\"/></body>",
        ),
        "不存在",
    );
}
#[test]
fn rejects_broken_nav_anchor_and_external_entities() {
    rejects(
        &changed(
            "EPUB/nav.xhtml",
            "chapter-001.xhtml#",
            "chapter-001.xhtml#missing-",
        ),
        "錨點",
    );
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "<!DOCTYPE html>",
            "<!DOCTYPE html [<!ENTITY secret SYSTEM 'file:///secret'>]>",
        ),
        "XML",
    );
}
#[test]
fn reports_file_and_line() {
    let r = validate_epub(&changed(
        "EPUB/text/chapter-001.xhtml",
        "</body>",
        "\n<a href=\"#missing\">失效</a></body>",
    ));
    let issue = r
        .issues
        .iter()
        .find(|i| i.message.contains("錨點"))
        .unwrap();
    assert_eq!(issue.path, "EPUB/text/chapter-001.xhtml");
    assert!(issue.line.is_some());
}

#[test]
fn checks_css_resource_urls_and_syntax() {
    for rule in [
        "p{background:url(missing.png)}",
        "@import 'missing.css';",
        "p{background:url(\"missing.png\")}",
    ] {
        rejects(
            &changed(
                "EPUB/styles/book.css",
                ".underline",
                &format!("{rule}\n.underline"),
            ),
            "CSS 資源不存在",
        );
    }
    rejects(
        &changed(
            "EPUB/styles/book.css",
            ".underline",
            "p{background:url(\"bad\n)}\n.underline",
        ),
        "CSS",
    );
}

#[test]
fn rejects_invalid_xhtml_structure_and_namespace() {
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "</body>",
            "<p><div>壞層級</div></p></body>",
        ),
        "層級",
    );
    rejects(
        &changed(
            "EPUB/text/chapter-001.xhtml",
            "</body>",
            "<p xmlns=\"\">壞命名空間</p></body>",
        ),
        "命名空間",
    );
}
#[test]
fn rejects_corrupt_manifest_image() {
    let mut files = original();
    let opf = files
        .iter_mut()
        .find(|f| f.0 == "EPUB/package.opf")
        .unwrap();
    opf.1 = String::from_utf8(opf.1.clone())
        .unwrap()
        .replace(
            "</manifest>",
            "<item id=\"bad-image\" href=\"images/bad.png\" media-type=\"image/png\"/></manifest>",
        )
        .into_bytes();
    files.push((
        "EPUB/images/bad.png".into(),
        b"not png".to_vec(),
        CompressionMethod::Stored,
    ));
    rejects(&pack(files), "圖片內容損毀");
}
