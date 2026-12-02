#[path = "../tests/support/import_fixture.rs"]
mod samples;
use frontbook::{
    book::{id, Book},
    epub, epub_import,
};
fn main() {
    let out =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../test-results/import-fixtures");
    std::fs::create_dir_all(&out).unwrap();
    for v2 in [true, false] {
        let bytes = samples::fixture(v2, samples::BODY, "");
        let name = if v2 {
            "EPUB2-原目錄.epub"
        } else {
            "EPUB3-原目錄.epub"
        };
        std::fs::write(out.join(name), &bytes).unwrap();
        let got = epub_import::analyze(&bytes, name, None, &Default::default(), &|_| {}).unwrap();
        let book = got.book.unwrap();
        std::fs::write(
            out.join(format!("{name}.frontbook")),
            serde_json::to_vec_pretty(&book).unwrap(),
        )
        .unwrap();
    }
    for single in [false, true] {
        let mut b = Book::new();
        b.metadata.title = "長篇匯入驗收".into();
        b.metadata.author = "測試作者".into();
        b.chapters.clear();
        let count = if single { 1 } else { 20 };
        for c in 0..count {
            let mut chapter = Book::new().chapters.remove(0);
            chapter.title = format!("第{}章", c + 1);
            chapter.document.content[0].content[0].text = Some(chapter.title.clone());
            let value = "山海之間春風徐來文字記錄漫長旅途".repeat(if single { 14000 } else { 700 });
            chapter.document.content[1].content =
                vec![
                    serde_json::from_value(serde_json::json!({"type":"text","text":value}))
                        .unwrap(),
                ];
            chapter.id = id();
            b.chapters.push(chapter);
        }
        let bytes = epub::build(&b).unwrap();
        let start = std::time::Instant::now();
        let got = epub_import::analyze(&bytes, "長篇.epub", None, &Default::default(), &|_| {})
            .unwrap()
            .book
            .unwrap();
        let letters = got
            .chapters
            .iter()
            .map(|c| {
                c.document
                    .plain_text()
                    .chars()
                    .filter(|c| ('一'..='鿿').contains(c))
                    .count()
            })
            .sum::<usize>();
        assert!(letters >= 200000);
        let name = if single {
            "長篇-單章"
        } else {
            "長篇-多章"
        };
        std::fs::write(out.join(format!("{name}.epub")), &bytes).unwrap();
        std::fs::write(
            out.join(format!("{name}.frontbook")),
            serde_json::to_vec_pretty(&got).unwrap(),
        )
        .unwrap();
        let output = epub::build(&got).unwrap();
        frontbook::format_check::validate_epub(&output)
            .ensure_valid()
            .unwrap();
        std::fs::write(out.join(format!("{name}-重匯出.epub")), output).unwrap();
        println!(
            "{name}: {letters} 中文字，匯入／檢查／往返 {} ms",
            start.elapsed().as_millis()
        );
    }
}
