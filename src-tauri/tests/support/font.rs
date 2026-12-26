pub fn font() -> Vec<u8> {
    // 合成單表 SFNT，僅測試封裝及表目錄邊界。
    let mut font = vec![0; 32];
    font[1] = 1;
    font[5] = 1;
    font[12..16].copy_from_slice(b"name");
    font[23] = 28;
    font[27] = 4;
    font
}
