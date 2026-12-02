use frontbook::{
    book::{Book, Chapter},
    epub, storage,
};
use serde_json::json;
use std::{path::PathBuf, time::Instant};

fn main() {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "test-results/long-book".into()),
    );
    std::fs::create_dir_all(&output).unwrap();
    let mut book = Book::new();
    book.metadata.title = "山海長途：二十萬字壓力測試書".into();
    book.metadata.author = "frontBook 合成測試資料".into();
    book.chapters.clear();
    let passages = [
        "清晨的山城還籠罩在薄霧裡，石階上的露水映著微光。旅人推開木門，看見遠處河流繞過田野，村民正沿著堤岸走向集市。他把昨日記下的地名重新讀了一遍，決定先到橋頭詢問渡船的消息。",
        "午後風聲穿過竹林，樹影在書頁之間輕輕搖動。她記起祖母說過的故事，那些失散的信件與未完成的約定，彷彿都藏在眼前這條古道上。只要繼續前行，總會有人記得當年的名字。",
        "夜色降臨以後，海港亮起一盞又一盞燈。船夫坐在岸邊修補漁網，孩子追著浪花奔跑，老人則安靜聽著潮聲。遠行的人望向星空，在心裡安排明日的路線，也想著如何向家人描述這段旅程。",
        "雨停時街道漸漸恢復喧鬧，屋簷滴下的水珠落進青石縫裡。掌櫃端來熱茶，攤開一張畫滿河川的舊地圖，指著山脈後方的村落說，那裡仍保存許多珍貴的手稿，值得花上幾天仔細查訪。",
    ];
    let mut chinese = 0usize;
    for chapter in 0..24 {
        let title = format!("第 {} 章　山海之間的旅途", chapter + 1);
        let mut nodes = vec![
            json!({"type":"heading","attrs":{"id":format!("h-{chapter}"),"level":1,"toc":true},"content":[{"type":"text","text":title}]}),
        ];
        for paragraph in 0..80 {
            let mut text = format!("第 {} 段。", paragraph + 1);
            while text
                .chars()
                .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
                .count()
                < 130
            {
                text.push_str(passages[(chapter + paragraph) % passages.len()]);
            }
            chinese += text
                .chars()
                .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
                .count();
            nodes.push(json!({"type":"paragraph","attrs":{"id":format!("p-{chapter}-{paragraph}"),"style":"body"},"content":[{"type":"text","text":text}]}));
        }
        nodes.push(json!({"type":"paragraph","attrs":{"id":format!("features-{chapter}"),"style":"body"},"content":[
            {"type":"ruby","attrs":{"annotation":"ㄕㄢ ㄏㄞˇ"},"content":[{"type":"text","text":"山海"}]},
            {"type":"text","text":"𠮷與😀，直排數字"},{"type":"tcy","content":[{"type":"text","text":"24"}]},
            {"type":"footnote","attrs":{"id":format!("note-{chapter}"),"text":"此為合成長文的註腳，供測試跳轉及返回。"}},
            {"type":"text","text":"前往下一章","marks":[{"type":"link","attrs":{"href":format!("chapter:chapter-{}#h-{}",(chapter+1)%24,(chapter+1)%24)}}]}
        ]}));
        book.chapters.push(Chapter {
            id: format!("chapter-{chapter}"),
            title,
            include_in_toc: true,
            linear: true,
            cover: false,
            document: serde_json::from_value(json!({"type":"doc","content":nodes})).unwrap(),
        });
    }
    assert!(chinese >= 200_000);
    let start = Instant::now();
    storage::save(&output.join("long-book.frontbook"), &book).unwrap();
    let save_ms = start.elapsed().as_millis();
    let start = Instant::now();
    let reopened = storage::load(&output.join("long-book.frontbook")).unwrap();
    let load_ms = start.elapsed().as_millis();
    assert_eq!(
        serde_json::to_value(&book).unwrap(),
        serde_json::to_value(&reopened).unwrap()
    );
    let start = Instant::now();
    epub::write(&output.join("long-book.epub"), &book).unwrap();
    let export_ms = start.elapsed().as_millis();
    let result = json!({"chinese_characters_body_only":chinese,"chapters":24,"paragraphs":1920,"save_ms":save_ms,"load_ms":load_ms,"export_ms":export_ms,"synthetic":true});
    std::fs::write(
        output.join("generation.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .unwrap();
    println!("{result}");
}
