use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};
use zip::{CompressionMethod, ZipArchive};
const MAX_ENTRY: u64 = 64 * 1024 * 1024;
const MAX_TOTAL: u64 = 256 * 1024 * 1024;
pub fn read_zip(bytes: &[u8], strict: bool) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("ZIP 無法讀取：{e}"))?;
    if zip.is_empty() || zip.len() > 10000 {
        return Err("ZIP 檔案數量無效或超過限制。".into());
    }
    let first = zip.by_index(0).map_err(|e| e.to_string())?;
    if strict
        && (first.name() != "mimetype"
            || first.header_start() != 0
            || first.compression() != CompressionMethod::Stored
            || bytes.get(28..30) != Some(&[0, 0]))
    {
        return Err("mimetype 必須是 ZIP 首項、不壓縮且無額外欄位。".into());
    }
    drop(first);
    let mut files = BTreeMap::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| format!("ZIP 項目損毀：{e}"))?;
        let name = file.name().to_string();
        if name.starts_with('/')
            || name.contains(['\\', ':', '\0'])
            || name
                .split('/')
                .any(|p| p == ".." || p == "." || p.is_empty() && !name.ends_with('/'))
        {
            return Err(format!("ZIP 路徑無效：{name}"));
        }
        if file.is_dir() {
            continue;
        }
        if file.size() > MAX_ENTRY || total.saturating_add(file.size()) > MAX_TOTAL {
            return Err("ZIP 解壓大小超過限制。".into());
        }
        let mut data = Vec::new();
        (&mut file)
            .take(MAX_ENTRY + 1)
            .read_to_end(&mut data)
            .map_err(|e| format!("ZIP 項目讀取失敗：{name}：{e}"))?;
        total += data.len() as u64;
        if data.len() as u64 > MAX_ENTRY || total > MAX_TOTAL {
            return Err("ZIP 解壓大小超過限制。".into());
        }
        if files.insert(name.clone(), data).is_some() {
            return Err(format!("ZIP 路徑重複：{name}"));
        }
    }
    if strict && files.get("mimetype").map(Vec::as_slice) != Some(b"application/epub+zip") {
        return Err("mimetype 內容必須為 application/epub+zip。".into());
    }
    Ok(files)
}
fn decode(value: &str) -> Result<String, String> {
    let b = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return Err("參照中的百分比編碼無效。".into());
            }
            let n = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or("參照中的百分比編碼無效。")?;
            out.push(n);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "參照不是有效的 UTF-8。".into())
}
pub fn resolve(source: &str, uri: &str) -> Result<(String, Option<String>), String> {
    let (path, anchor) = uri
        .split_once('#')
        .map_or((uri, None), |(p, a)| (p, Some(a)));
    let path = decode(path)?;
    let anchor = anchor.map(decode).transpose()?;
    if path.is_empty() {
        return Ok((source.into(), anchor));
    }
    if path.starts_with('/') || path.contains(['\\', ':', '?', '\0']) {
        return Err("資源參照路徑無效。".into());
    }
    let mut parts: Vec<&str> = source
        .rsplit_once('/')
        .map_or(Vec::new(), |(p, _)| p.split('/').collect());
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err("資源參照路徑超出 EPUB。".into());
                }
            }
            "" => return Err("資源參照路徑無效。".into()),
            _ => parts.push(part),
        }
    }
    Ok((parts.join("/"), anchor))
}
