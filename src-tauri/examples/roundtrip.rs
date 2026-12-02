use frontbook::{epub, storage};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(args.next().expect("需要來源專案路徑"));
    let output = PathBuf::from(args.next().expect("需要輸出專案路徑"));
    let book = storage::load(&input).expect("來源專案必須通過驗證");
    storage::save(&output, &book).expect("儲存往返專案");
    epub::write(&output.with_extension("epub"), &book).expect("匯出往返 EPUB");
}
