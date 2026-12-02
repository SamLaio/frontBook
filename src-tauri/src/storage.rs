use crate::book::Book;
use std::{fs, io::Write, path::Path};

pub const MAX_PROJECT_BYTES: u64 = 80_000_000;
pub fn load(path: &Path) -> Result<Book, String> {
    if fs::metadata(path)
        .map_err(|e| format!("無法讀取專案：{e}"))?
        .len()
        > MAX_PROJECT_BYTES
    {
        return Err("專案超過 80 MB 限制。".into());
    }
    let mut book: Book =
        serde_json::from_slice(&fs::read(path).map_err(|e| format!("讀取失敗：{e}"))?)
            .map_err(|e| format!("專案格式損毀或不支援：{e}"))?;
    book.validate(false)?;
    if book.schema_version == 1 {
        book.schema_version = 2;
    }
    Ok(book)
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp =
        tempfile::NamedTempFile::new_in(parent).map_err(|e| format!("無法建立暫存檔：{e}"))?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| format!("寫入失敗，原檔已保留：{e}"))?;
    temp.persist(path)
        .map_err(|e| format!("無法替換檔案，原檔已保留：{e}"))?;
    Ok(())
}
pub fn save(path: &Path, book: &Book) -> Result<(), String> {
    book.validate(false)?;
    let bytes = serde_json::to_vec_pretty(book).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err("專案超過 80 MB 限制。".into());
    }
    if path.exists() {
        load(path)?;
        let backup = path.with_extension("frontbook.bak");
        atomic_write(&backup, &fs::read(path).map_err(|e| e.to_string())?)?;
    }
    atomic_write(path, &bytes)
}
