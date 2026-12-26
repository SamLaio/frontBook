use frontbook::{book::Book, epub, epub_import};
#[test]
fn imports_own_epub_with_original_toc() {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    let bytes = epub::build(&b).unwrap();
    let imported =
        epub_import::analyze(&bytes, "自己的書.epub", None, &Default::default(), &|_| {}).unwrap();
    assert!(imported.book.is_some(), "{:?}", imported.issues);
    let got = imported.book.unwrap();
    assert_eq!(got.schema_version, 2);
    assert_eq!(got.chapters.len(), 1);
    assert_eq!(got.toc_mode, "original");
    assert_eq!(got.toc[0].label, "第一章");
    got.validate(false).unwrap();
    assert!(frontbook::format_check::validate_epub(&epub::build(&got).unwrap()).is_valid());
}

#[path = "support/font.rs"]
mod fonts;
#[path = "support/import_fixture.rs"]
mod samples;
use samples::{fixture, BODY};
#[test]
fn epub2_and_3_preserve_order_toc_notes_and_images() {
    for v2 in [true, false] {
        let bytes = fixture(v2, BODY, "");
        let result =
            epub_import::analyze(&bytes, "fixture.epub", None, &Default::default(), &|_| {})
                .unwrap();
        assert!(result.book.is_some(), "{:?}", result.issues);
        let b = result.book.unwrap();
        assert_eq!(b.chapters.len(), 3);
        assert_eq!(b.chapters[0].title, "乙檔");
        assert!(!b.chapters[2].linear);
        assert_eq!(b.assets.len(), 1);
        assert_eq!(b.metadata.author, "甲、乙");
        assert_eq!(b.toc_mode, "original");
        assert!(serde_json::to_string(&b.toc)
            .unwrap()
            .contains("原書第一節"));
        assert!(b.chapters[1].document.plain_text().contains('𠮷'));
        assert!(b.chapters[1].document.plain_text().contains('\u{a0}'));
        let output = epub::build(&b).unwrap();
        let report = frontbook::format_check::validate_epub(&output);
        assert!(report.is_valid(), "{}", report.summary());
    }
}
#[test]
fn rejects_fixed_layout_dtd_and_missing_targets() {
    assert!(epub_import::analyze(
        &fixture(
            false,
            BODY,
            r#"<meta property="rendition:layout">pre-paginated</meta>"#
        ),
        "fixed.epub",
        None,
        &Default::default(),
        &|_| {}
    )
    .is_err());
    for body in [
        BODY.replace("#note", "#missing"),
        BODY.replace("第一章", "<!ENTITY x SYSTEM 'file:///secret'>"),
        BODY.replace("</p>", "<math><mi>x</mi></math></p>"),
    ] {
        let result = epub_import::analyze(
            &fixture(false, &body, ""),
            "bad.epub",
            None,
            &Default::default(),
            &|_| {},
        );
        assert!(result.is_err() || result.unwrap().book.is_none());
    }
}
#[test]
fn cancellation_and_duplicate_ids() {
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert!(epub_import::analyze(
        &fixture(false, BODY, ""),
        "cancel.epub",
        None,
        &cancelled,
        &|_| {}
    )
    .unwrap_err()
    .contains("取消"));
    let body = BODY.replace("id=\"p\"", "id=\"same\"");
    let r = epub_import::analyze(
        &fixture(false, &body, ""),
        "dup.epub",
        None,
        &Default::default(),
        &|_| {},
    )
    .unwrap();
    assert!(r.book.is_none());
    assert!(r.issues.iter().any(|i| i.message.contains("重複")));
}

#[test]
fn own_footnotes_and_cover_are_not_duplicated() {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    let image = frontbook::book::Asset {
        id: "cover-image-test".into(),
        name: "cover.png".into(),
        mime: "image/png".into(),
        data: {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.encode(include_bytes!("../icons/icon.png"))
        },
    };
    b.cover_id = Some(image.id.clone());
    b.assets.push(image);
    b.chapters[0].document.content[1].content.push(
        serde_json::from_value(
            serde_json::json!({"type":"footnote","attrs":{"id":"test-note","text":"註腳只有一次"}}),
        )
        .unwrap(),
    );
    let bytes = epub::build(&b).unwrap();
    let r = epub_import::analyze(&bytes, "cover.epub", None, &Default::default(), &|_| {}).unwrap();
    assert!(r.book.is_some(), "{:?}", r.issues);
    let imported = r.book.unwrap();
    assert!(imported.chapters.iter().any(|c| c.cover));
    let raw = serde_json::to_string(&imported).unwrap();
    assert!(raw.contains("footnote"));
    let output = epub::build(&imported).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(output)).unwrap();
    assert!(!z.file_names().any(|n| n == "EPUB/text/cover.xhtml"));
    let mut body = String::new();
    use std::io::Read;
    z.by_name("EPUB/text/chapter-002.xhtml")
        .unwrap()
        .read_to_string(&mut body)
        .unwrap();
    assert_eq!(body.matches("註腳只有一次").count(), 1);
}

fn rewrite(
    bytes: &[u8],
    f: impl Fn(&str, Vec<u8>) -> Vec<u8>,
    extras: Vec<(&str, Vec<u8>)>,
) -> Vec<u8> {
    use std::io::{Read, Write};
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for i in 0..src.len() {
        let mut file = src.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = vec![];
        file.read_to_end(&mut data).unwrap();
        let data = f(&name, data);
        out.start_file(
            &name,
            zip::write::SimpleFileOptions::default().compression_method(file.compression()),
        )
        .unwrap();
        out.write_all(&data).unwrap();
    }
    for (name, data) in extras {
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}
#[test]
fn generated_content_only_allows_layout_whitespace_and_empty_values() {
    let source = fixture(false, BODY, "");
    for (value, allowed) in [
        (r#""\a""#, true),
        (r#"'' /* 分隔 */ " \00000A \9 ""#, true),
        ("NONE", true),
        ("normal", true),
        (r#""\a" "註""#, false),
        (r#"'\2605'"#, false),
        (r#"" " counter(note)"#, false),
        ("attr(title)", false),
    ] {
        let bytes = rewrite(
            &source,
            |path, data| {
                if path.ends_with("book.css") {
                    format!("p.byline span.details:before{{content:{value}}}").into_bytes()
                } else {
                    data
                }
            },
            vec![],
        );
        let result =
            epub_import::analyze(&bytes, "style.epub", None, &Default::default(), &|_| {}).unwrap();
        assert_eq!(
            result.book.is_some(),
            allowed,
            "{value}: {:?}",
            result.issues
        );
        assert!(result
            .issues
            .iter()
            .any(|i| !i.blocking && i.message.contains("未完整還原樣式：content")));
        assert_eq!(
            result
                .issues
                .iter()
                .any(|i| i.blocking && i.message.contains("CSS 偽元素")),
            !allowed
        );
    }
}

#[test]
fn multiple_renditions_require_selection() {
    let bytes = rewrite(
        &fixture(false, BODY, ""),
        |path, b| {
            if path == "META-INF/container.xml" {
                String::from_utf8(b).unwrap().replace("</rootfiles>","<rootfile full-path=\"Books/中文/package.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles>").into_bytes()
            } else {
                b
            }
        },
        vec![],
    );
    let pick =
        epub_import::analyze(&bytes, "multi.epub", None, &Default::default(), &|_| {}).unwrap();
    assert_eq!(pick.roots.len(), 2);
    assert!(pick.book.is_none());
    assert!(
        epub_import::analyze(&bytes, "multi.epub", Some(1), &Default::default(), &|_| {})
            .unwrap()
            .book
            .is_some()
    );
    assert!(
        epub_import::analyze(&bytes, "multi.epub", Some(99), &Default::default(), &|_| {}).is_err()
    );
}
#[test]
fn preserves_font_families_and_embedded_faces() {
    let body = r#"<h1 id="same">標題</h1><p id="p" class="alt">段落<span style="font-family: 'Mixed Case', sans-serif"><b>行內</b></span></p>"#;
    let css = r#"
        @font-face { font-family:"書體 TC"; font-weight:700; font-style:italic;
                     src:local('書體 TC'),url(https://example.org/a.ttf),url('../Fonts/a%20b.ttf') format('truetype') }
        @font-face { font-family:'外部'; src:url(https://example.org/external.ttf) }
        @font-face { font-family:'毀損'; src:url(../Fonts/bad.ttf) }
        html { font-family: "書體 TC", serif }
        .alt { font-family: MingLiU, serif }
    "#;
    let bytes = rewrite(
        &fixture(false, body, ""),
        |p, b| {
            if p.ends_with("package.opf") {
                String::from_utf8(b).unwrap().replace("</manifest>", r#"<item id="font" href="Fonts/a%20b.ttf" media-type="application/vnd.ms-opentype"/><item id="bad" href="Fonts/bad.ttf" media-type="font/ttf"/></manifest>"#).into_bytes()
            } else if p.ends_with("book.css") {
                css.as_bytes().to_vec()
            } else {
                b
            }
        },
        vec![
            ("Books/中文/Fonts/a b.ttf", fonts::font()),
            ("Books/中文/Fonts/bad.ttf", vec![0; 10]),
        ],
    );
    let analyze = |data: &[u8]| {
        epub_import::analyze(data, "字型.epub", None, &Default::default(), &|_| {}).unwrap()
    };
    let result = analyze(&bytes);
    assert_eq!(
        result
            .issues
            .iter()
            .filter(|i| i.message.contains("「外部」") && !i.blocking)
            .count(),
        1
    );
    assert!(result
        .issues
        .iter()
        .any(|i| i.message.contains("毀損") && !i.blocking));
    let book = result.book.expect("無效字型可略過");
    for b in [&book, &analyze(&epub::build(&book).unwrap()).book.unwrap()] {
        assert_eq!(b.font_family, r#""書體 TC", serif"#);
        assert_eq!(b.fonts.len(), 1);
        let font = &b.fonts[0];
        assert_eq!(font.family, "書體 TC");
        assert_eq!(font.weight, "700");
        assert_eq!(font.style, "italic");
        assert_eq!(font.mime, "font/ttf");
        assert_eq!(font.bytes().unwrap(), fonts::font());
        let p = b.chapters[1]
            .document
            .content
            .iter()
            .find(|n| n.kind == "paragraph" && n.plain_text().contains("行內"))
            .unwrap();
        assert_eq!(p.attr("font_family"), "MingLiU, serif");
        let mark = p
            .content
            .iter()
            .flat_map(|n| &n.marks)
            .find(|m| m.kind == "fontFamily")
            .unwrap();
        assert_eq!(mark.attrs["font_family"], "'Mixed Case', sans-serif");
    }
}

#[test]
fn blocks_drm_but_allows_obfuscated_fonts() {
    let encrypted=r#"<encryption><EncryptedData><EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/><CipherData><CipherReference URI="Books/中文/Images/pic.png"/></CipherData></EncryptedData></encryption>"#.as_bytes().to_vec();
    let bytes = rewrite(
        &fixture(false, BODY, ""),
        |_, b| b,
        vec![("META-INF/encryption.xml", encrypted)],
    );
    assert!(
        epub_import::analyze(&bytes, "drm.epub", None, &Default::default(), &|_| {})
            .unwrap_err()
            .contains("DRM")
    );
    let font_xml="<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.idpf.org/2008/embedding\"/><CipherData><CipherReference URI=\"Books/中文/Fonts/a.otf\"/></CipherData></EncryptedData></encryption>".as_bytes().to_vec();
    let bytes = rewrite(
        &fixture(false, BODY, ""),
        |p, b| {
            if p.ends_with("package.opf") {
                String::from_utf8(b).unwrap().replace("</manifest>","<item id=\"font\" href=\"Fonts/a.otf\" media-type=\"font/otf\"/></manifest>").into_bytes()
            } else if p.ends_with("book.css") {
                b"@font-face {font-family: Protected; src:url(../Fonts/a.otf)} body {font-family: Protected, serif}".to_vec()
            } else {
                b
            }
        },
        vec![
            ("META-INF/encryption.xml", font_xml),
            ("Books/中文/Fonts/a.otf", fonts::font()),
        ],
    );
    let r = epub_import::analyze(&bytes, "font.epub", None, &Default::default(), &|_| {}).unwrap();
    let book = r.book.unwrap();
    assert!(book.fonts.is_empty());
    assert_eq!(book.font_family, "Protected, serif");
    assert!(r.issues.iter().any(|i| i.message.contains("字型")));
}
#[test]
fn crc_path_and_mixed_writing_mode_are_blocked() {
    let mut corrupt = fixture(false, BODY, "");
    corrupt[38] ^= 1;
    assert!(
        epub_import::analyze(&corrupt, "crc.epub", None, &Default::default(), &|_| {}).is_err()
    );
    let path = rewrite(
        &fixture(false, BODY, ""),
        |_, b| b,
        vec![("../escape", vec![])],
    );
    assert!(epub_import::analyze(&path, "path.epub", None, &Default::default(), &|_| {}).is_err());
    let body = BODY.replace(
        "class=\"indent\"",
        "class=\"indent\" style=\"writing-mode:vertical-rl\"",
    );
    let r = epub_import::analyze(
        &fixture(false, &body, ""),
        "mixed.epub",
        None,
        &Default::default(),
        &|_| {},
    )
    .unwrap();
    assert!(r.book.is_none());
    assert!(r.issues.iter().any(|i| i.message.contains("混合")));
}
#[test]
fn standalone_title_and_copyright_pages_follow_main_writing_mode() {
    for (marker, kind) in [
        (r#"class="tittlepage""#, "書名頁"),
        (r#"class="copyright""#, "版權頁"),
        (r#"epub:type="frontmatter titlepage""#, "書名頁"),
        (r#"epub:type="copyright-page""#, "版權頁"),
    ] {
        let page = format!(
            r#"<div xmlns:epub="http://www.idpf.org/2007/ops" {marker}><h1 id="same">書名</h1><div class="bookrule"><p>出版資訊</p></div></div>"#
        );
        let bytes = rewrite(
            &fixture(false, &page, ""),
            |path, data| {
                if path.ends_with("b.xhtml") {
                    String::from_utf8(data)
                        .unwrap()
                        .replace("<body>", r#"<body style="writing-mode:vertical-rl">"#)
                        .into_bytes()
                } else if path.ends_with("book.css") {
                    "p{color:red}".repeat(2000).into_bytes()
                } else {
                    data
                }
            },
            vec![],
        );
        let result =
            epub_import::analyze(&bytes, "pages.epub", None, &Default::default(), &|_| {}).unwrap();
        let book = result.book.unwrap();
        assert!(book.vertical);
        assert_eq!(book.chapters[0].title, "乙檔");
        let page = &book.chapters[1];
        assert!(page.linear);
        assert!(page.document.plain_text().contains("出版資訊"));
        assert!(page
            .document
            .content
            .iter()
            .any(|n| n.kind == "heading" && n.plain_text() == "書名"));
        assert_eq!(result.issues.len(), 2000);
        let notice = &result.issues[0];
        assert!(!notice.blocking && notice.path.ends_with("a.xhtml"));
        assert!(notice.message.contains(kind) && notice.message.contains("轉為直排"));
    }
}

#[test]
fn mixed_body_and_unsupported_page_directions_still_block_import() {
    for body in [
        r#"<div class="titlepage"><h1 id="same" style="writing-mode:vertical-rl">標題</h1></div><p>正文</p>"#,
        r#"<div class="page" style="writing-mode:vertical-rl"><h1 id="same">正文</h1></div>"#,
        r#"<div class="copyright" style="writing-mode:vertical-lr"><p id="same">出版資訊</p></div>"#,
    ] {
        let result = epub_import::analyze(
            &fixture(false, body, ""),
            "pages.epub",
            None,
            &Default::default(),
            &|_| {},
        )
        .unwrap();
        assert!(result.book.is_none());
        assert!(result.issues.iter().any(|i| i.blocking
            && (i.message.contains("混合橫直排") || i.message.contains("不支援的書寫方向"))));
    }
}

#[test]
fn without_main_text_mixed_title_and_copyright_pages_still_block_import() {
    let page = r#"<section class="copyright"><p id="same">出版資訊</p></section>"#;
    let bytes = rewrite(
        &fixture(false, page, ""),
        |path, data| {
            if path.ends_with("b.xhtml") {
                String::from_utf8(data)
                    .unwrap()
                    .replace(
                        "<body>",
                        r#"<body class="titlepage" style="writing-mode:vertical-rl">"#,
                    )
                    .into_bytes()
            } else {
                data
            }
        },
        vec![],
    );
    let result =
        epub_import::analyze(&bytes, "pages.epub", None, &Default::default(), &|_| {}).unwrap();
    assert!(result.book.is_none());
    assert!(result
        .issues
        .iter()
        .any(|i| i.blocking && i.message.contains("混合橫直排")));
}

#[test]
fn percent_encoded_links_and_inline_order() {
    let bytes = fixture(
        false,
        &BODY.replace("Notes/notes.xhtml", "Notes/%6Eotes.xhtml"),
        "",
    );
    let b = epub_import::analyze(&bytes, "percent.epub", None, &Default::default(), &|_| {})
        .unwrap()
        .book
        .unwrap();
    let nodes = &b.chapters[1].document.content;
    let image = nodes.iter().position(|n| n.kind == "image").unwrap();
    assert_eq!(nodes[image - 1].plain_text(), "圖前");
    assert_eq!(nodes[image + 1].plain_text(), "圖後");
}

#[test]
fn imported_epub2_and_3_pass_external_checker() {
    for v2 in [true, false] {
        let bytes = rewrite(
            &fixture(v2, BODY, ""),
            |p, b| {
                if p.ends_with("package.opf") {
                    String::from_utf8(b)
                        .unwrap()
                        .replace(
                            "<itemref idref=\"b\"/><itemref idref=\"a\"/>",
                            "<itemref idref=\"a\"/><itemref idref=\"b\"/>",
                        )
                        .into_bytes()
                } else {
                    b
                }
            },
            vec![],
        );
        let b = epub_import::analyze(&bytes, "valid.epub", None, &Default::default(), &|_| {})
            .unwrap()
            .book
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("imported.epub");
        epub::write(&path, &b).unwrap();
        let checked = std::process::Command::new("java")
            .arg("-Dfile.encoding=UTF-8")
            .arg("-jar")
            .arg(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../tools/epubcheck-5.4.0/epubcheck.jar"),
            )
            .arg(path)
            .args(["--locale", "en"])
            .output()
            .unwrap();
        let report = format!(
            "{}{}",
            String::from_utf8_lossy(&checked.stdout),
            String::from_utf8_lossy(&checked.stderr)
        );
        assert!(checked.status.success(), "{report}");
        assert!(report.contains("0 errors / 0 warnings"), "{report}");
    }
}
#[test]
fn fixed_image_cover_does_not_make_a_reflowable_book_fixed() {
    let mut book = Book::new();
    book.metadata.author = "測試作者".into();
    book.assets.push(frontbook::book::Asset {
        id: "cover-image".into(),
        name: "cover.png".into(),
        mime: "image/png".into(),
        data: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            include_bytes!("../icons/icon.png"),
        ),
    });
    book.cover_id = Some("cover-image".into());
    let bytes = rewrite(
        &epub::build(&book).unwrap(),
        |name, data| {
            if name.ends_with("package.opf") {
                String::from_utf8(data).unwrap().replace("<itemref idref=\"cover-page\"/>", "<itemref idref=\"cover-page\" properties=\"rendition:layout-pre-paginated rendition:spread-none\"/>").into_bytes()
            } else {
                data
            }
        },
        vec![],
    );
    let result = epub_import::analyze(
        &bytes,
        "cover-layout.epub",
        None,
        &Default::default(),
        &|_| {},
    )
    .unwrap();
    let imported = result.book.expect("固定圖片封面不應阻擋流式正文");
    assert!(imported.chapters[0].cover);
    assert!(result
        .issues
        .iter()
        .any(|i| !i.blocking && i.message.contains("固定版面圖片頁")));
    assert!(frontbook::format_check::validate_epub(&epub::build(&imported).unwrap()).is_valid());
}

#[test]
fn layout_overrides_are_per_spine_item_and_exact_tokens() {
    let bytes = fixture(false, BODY, "");
    for (properties, accepted) in [
        ("rendition:layout-pre-paginated", false),
        ("other:rendition:layout-pre-paginated-suffix", true),
    ] {
        let input = rewrite(
            &bytes,
            |name, data| {
                if name.ends_with("package.opf") {
                    String::from_utf8(data)
                        .unwrap()
                        .replace(
                            "<itemref idref=\"a\"/>",
                            &format!("<itemref idref=\"a\" properties=\"{properties}\"/>"),
                        )
                        .into_bytes()
                } else {
                    data
                }
            },
            vec![],
        );
        let got = epub_import::analyze(&input, "override.epub", None, &Default::default(), &|_| {});
        assert_eq!(got.is_ok_and(|a| a.book.is_some()), accepted);
    }
    let input = rewrite(
        &bytes,
        |name, data| {
            if name.ends_with("package.opf") {
                String::from_utf8(data)
                    .unwrap()
                    .replace(
                        "</metadata>",
                        "<meta property=\"rendition:layout\">pre-paginated</meta></metadata>",
                    )
                    .replace(
                        "<itemref ",
                        "<itemref properties=\"rendition:layout-reflowable\" ",
                    )
                    .into_bytes()
            } else {
                data
            }
        },
        vec![],
    );
    assert!(epub_import::analyze(
        &input,
        "reflow-override.epub",
        None,
        &Default::default(),
        &|_| {}
    )
    .unwrap()
    .book
    .is_some());
}

#[test]
fn imports_fixed_layout_image_pages_in_reading_order() {
    let body = r#"<div id="same"><p id="p"><img src="../Images/pic.png" alt="第一頁"/></p></div>"#;
    let bytes = rewrite(
        &fixture(false, body, ""),
        |name, data| {
            if name.ends_with("package.opf") {
                String::from_utf8(data)
                    .unwrap()
                    .replace(
                        "</metadata>",
                        "<meta property=\"rendition:layout\">pre-paginated</meta></metadata>",
                    )
                    .into_bytes()
            } else if name.ends_with("Text/b.xhtml") {
                String::from_utf8(data)
                    .unwrap()
                    .replace(
                        "<h1 id=\"same\">第二章</h1><p>另一章文字</p>",
                        "<p id=\"same\"><img src=\"../Images/pic.png\" alt=\"第二頁\"/></p>",
                    )
                    .into_bytes()
            } else {
                data
            }
        },
        vec![],
    );
    let result = epub_import::analyze(
        &bytes,
        "image-pages.epub",
        None,
        &Default::default(),
        &|_| {},
    )
    .unwrap();
    let book = result.book.unwrap_or_else(|| panic!("{:?}", result.issues));
    assert_eq!(book.chapters[0].title, "乙檔");
    assert_eq!(book.chapters[1].title, "甲檔");
    assert_eq!(
        result
            .issues
            .iter()
            .filter(|i| i.message.contains("固定版面圖片頁"))
            .count(),
        2
    );
    assert!(frontbook::format_check::validate_epub(&epub::build(&book).unwrap()).is_valid());
}
