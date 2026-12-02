use base64::{engine::general_purpose::STANDARD, Engine};
use frontbook::{
    book::{Asset, Book},
    epub,
    import_jobs::ImportJobs,
};
#[test]
fn import_preview_embeds_cover_and_styles() {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    b.assets.push(Asset {
        id: "cover-image-test".into(),
        name: "cover.png".into(),
        mime: "image/png".into(),
        data: STANDARD.encode(include_bytes!("../icons/32x32.png")),
    });
    b.cover_id = Some("cover-image-test".into());
    let mut jobs = ImportJobs::default();
    let id = jobs.insert("book.epub".into(), epub::build(&b).unwrap());
    jobs.start(&id, None).unwrap();
    let job = jobs.get(&id).unwrap();
    for _ in 0..200 {
        let status = job.lock().unwrap().status.clone();
        if status.state == "ready" {
            assert!(
                status.preview.contains("src=\"data:image/png;base64,"),
                "封面必須可在隔離預覽載入"
            );
            assert!(status.preview.contains("<style>"), "預覽必須包含轉換後 CSS");
            assert!(!status.preview.contains("src=\"../images/"));
            return;
        }
        assert!(
            !["error", "blocked"].contains(&status.state.as_str()),
            "{}",
            status.phase
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("匯入逾時");
}
