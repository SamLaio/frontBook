use base64::{engine::general_purpose::STANDARD, Engine};
use frontbook::{
    book::{Asset, Book, Chapter},
    epub, storage,
};
use serde_json::json;
fn main() {
    let dir = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "../test-results".into()),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut book = Book::new();
    book.metadata.title = "島嶼的第一頁".into();
    book.metadata.author = "frontBook 測試作者".into();
    book.vertical = true;
    book.assets.push(Asset {
        id: "asset-one".into(),
        name: "封面圖.png".into(),
        mime: "image/png".into(),
        data: STANDARD.encode(include_bytes!("../icons/icon.png")),
    });
    book.cover_id = Some("asset-one".into());
    book.chapters[0].id = "chapter-one".into();
    book.chapters[0].title = "第一章".into();
    book.chapters[0].document=serde_json::from_value(json!({"type":"doc","content":[
      {"type":"heading","attrs":{"id":"h-one","level":1,"toc":true},"content":[{"type":"text","text":"島嶼的第一頁"}]},
      {"type":"paragraph","attrs":{"id":"p-one","style":"body"},"content":[
        {"type":"text","text":"午後的風穿過窗邊。"},
        {"type":"ruby","attrs":{"annotation":"ㄨㄣˊ ㄗˋ"},"content":[{"type":"text","text":"文字"}]},
        {"type":"text","text":"與數字"},{"type":"tcy","content":[{"type":"text","text":"12"}]},
        {"type":"footnote","attrs":{"id":"note-one","text":"這是一則雙向跳轉的註腳。"}},
        {"type":"text","text":"第二章","marks":[{"type":"link","attrs":{"href":"chapter:chapter-two#h-two"}}]}
      ]},
      {"type":"heading","attrs":{"id":"h-section","level":2,"toc":true},"content":[{"type":"text","text":"小節標題"}]},
      {"type":"image","attrs":{"id":"image-one","assetId":"asset-one","alt":"綠色書籍標誌","caption":"圖一：測試插圖","width":60}},
      {"type":"bullet_list","attrs":{"id":"list-one"},"content":[{"type":"list_item","attrs":{"id":"item-one"},"content":[{"type":"paragraph","attrs":{"id":"p-list","style":"body"},"content":[{"type":"text","text":"清單內容","marks":[{"type":"strong"},{"type":"em"}]}]}]}]}
    ]})).unwrap();
    book.chapters.push(Chapter{id:"chapter-two".into(),title:"第二章".into(),include_in_toc:true,linear:true,cover:false,document:serde_json::from_value(json!({"type":"doc","content":[{"type":"heading","attrs":{"id":"h-two","level":1,"toc":true},"content":[{"type":"text","text":"第二章"}]},{"type":"paragraph","attrs":{"id":"p-two","style":"poem"},"content":[{"type":"text","text":"𠮷與😀，文字往返測試。"}]}]})).unwrap()});
    storage::save(&dir.join("fixture.frontbook"), &book).unwrap();
    epub::write(&dir.join("fixture.epub"), &book).unwrap();
    println!("{}", dir.join("fixture.epub").display());
}
