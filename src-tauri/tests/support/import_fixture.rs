use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
pub fn fixture(v2: bool, body: &str, extra: &str) -> Vec<u8> {
    let prefix = "Books/中文";
    let opf = format!(
        r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="{}" unique-identifier="uid"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="uid">fixture</dc:identifier><dc:title>匯入測試</dc:title><dc:creator>甲</dc:creator><dc:creator>乙</dc:creator><dc:language>zh-TW</dc:language><dc:subject>保留未知欄位</dc:subject></metadata><manifest><item id="a" href="Text/a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="Text/b.xhtml" media-type="application/xhtml+xml"/><item id="n" href="Notes/notes.xhtml" media-type="application/xhtml+xml"/><item id="pic" href="Images/pic.png" media-type="image/png"/><item id="css" href="Styles/book.css" media-type="text/css"/><item id="toc" href="{}" media-type="{}" {}/></manifest><spine {}><itemref idref="b"/><itemref idref="a"/></spine>{extra}</package>"#,
        if v2 { "2.0" } else { "3.0" },
        if v2 { "toc.ncx" } else { "nav.xhtml" },
        if v2 {
            "application/x-dtbncx+xml"
        } else {
            "application/xhtml+xml"
        },
        if v2 { "" } else { "properties=\"nav\"" },
        if v2 { "toc=\"toc\"" } else { "" }
    );
    let shell = |name: &str, body: &str| {
        format!(
            r#"<?xml version="1.0"?><!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd"><html xmlns="http://www.w3.org/1999/xhtml"><head><title>{name}</title><link rel="stylesheet" href="../Styles/book.css"/></head><body>{body}</body></html>"#
        )
    };
    let a = shell("甲檔", body);
    let b = shell("乙檔", r#"<h1 id="same">第二章</h1><p>另一章文字</p>"#);
    let note = shell(
        "註腳",
        r##"<aside id="note"><p>註腳內容<a href="../Text/a.xhtml#p">返回</a></p></aside>"##,
    );
    let nav = if v2 {
        r##"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint id="n1"><navLabel><text>原書第一節</text></navLabel><content src="Text/a.xhtml#same"/><navPoint id="n2"><navLabel><text>原書第二節</text></navLabel><content src="Text/b.xhtml#same"/></navPoint></navPoint></navMap></ncx>"##.to_string()
    } else {
        r##"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>目錄</title></head><body><nav epub:type="toc"><ol><li><span>上卷</span><ol><li><a href="Text/a.xhtml#same">原書第一節</a></li><li><a href="Text/b.xhtml#same">原書第二節</a></li></ol></li></ol></nav></body></html>"##.to_string()
    };
    let container = format!(
        r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="{prefix}/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#
    );
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    let mut put = |name: &str, bytes: &[u8]| {
        z.start_file(
            name,
            SimpleFileOptions::default().compression_method(if name == "mimetype" {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            }),
        )
        .unwrap();
        z.write_all(bytes).unwrap();
    };
    put("mimetype", b"application/epub+zip");
    put("META-INF/container.xml", container.as_bytes());
    put(&format!("{prefix}/package.opf"), opf.as_bytes());
    put(&format!("{prefix}/Text/a.xhtml"), a.as_bytes());
    put(&format!("{prefix}/Text/b.xhtml"), b.as_bytes());
    put(&format!("{prefix}/Notes/notes.xhtml"), note.as_bytes());
    put(
        &format!("{prefix}/{}", if v2 { "toc.ncx" } else { "nav.xhtml" }),
        nav.as_bytes(),
    );
    put(&format!("{prefix}/Styles/book.css"),b"/* sample */ body{font-size:20px;line-height:1.8}.indent{text-indent:2em!important}.tcy{text-combine-upright:all}");
    put(
        &format!("{prefix}/Images/pic.png"),
        include_bytes!("../../icons/icon.png"),
    );
    z.finish().unwrap().into_inner()
}
pub const BODY: &str = r##"<h1 id="same">第一章</h1><p id="p" class="indent">漢字&nbsp;𠮷😀<a href="../Notes/notes.xhtml#note">註</a><ruby>文<rt>wen</rt></ruby><span class="tcy">12</span></p><p>圖前<img src="../Images/pic.png" alt="測試圖"/>圖後</p>"##;
