use frontbook::{
    book::{Book, TocEntry},
    epub, storage,
};
#[test]
fn migrates_v1_without_changing_nodes() {
    let book = Book::new();
    let mut old = serde_json::to_value(&book).unwrap();
    old["schema_version"] = 1.into();
    for key in ["toc_mode", "toc", "import_info"] {
        old.as_object_mut().unwrap().remove(key);
    }
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("v1.frontbook");
    let raw = serde_json::to_vec(&old).unwrap();
    std::fs::write(&p, &raw).unwrap();
    let loaded = storage::load(&p).unwrap();
    assert_eq!(loaded.schema_version, 2);
    assert_eq!(loaded.toc_mode, "auto");
    assert_eq!(
        serde_json::to_value(&loaded.chapters[0].document).unwrap(),
        old["chapters"][0]["document"]
    );
    assert_eq!(std::fs::read(p).unwrap(), raw);
}
#[test]
fn preserves_custom_toc_and_anchor() {
    let mut b = Book::new();
    b.metadata.author = "作者".into();
    b.toc_mode = "original".into();
    b.chapters[0].document.content[1].content.push(
        serde_json::from_value(serde_json::json!({"type":"anchor","attrs":{"id":"target"}}))
            .unwrap(),
    );
    b.toc = vec![TocEntry {
        label: "不同於章首的目錄".into(),
        chapter_id: b.chapters[0].id.clone(),
        anchor: Some("target".into()),
        children: vec![],
    }];
    b.validate(true).unwrap();
    let bytes = epub::build(&b).unwrap();
    assert!(frontbook::format_check::validate_epub(&bytes).is_valid());
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("v2.frontbook");
    storage::save(&p, &b).unwrap();
    assert_eq!(storage::load(&p).unwrap().toc[0].label, "不同於章首的目錄");
    b.chapters[0].document.content[1].content.clear();
    assert!(b.validate(false).is_err());
}
