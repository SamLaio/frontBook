use frontbook::{book::Book, epub, format_check::validate_epub};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};
fn original() -> Vec<(String, Vec<u8>, CompressionMethod)> {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    let bytes = epub::build(&b).unwrap();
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
