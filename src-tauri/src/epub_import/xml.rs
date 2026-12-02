pub fn text(bytes: &[u8]) -> Result<String, String> {
    let mut s = if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let le = bytes[0] == 0xff;
        if !(bytes.len() - 2).is_multiple_of(2) {
            return Err("UTF-16 文件長度無效。".into());
        }
        let units = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| {
                if le {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            })
            .collect::<Vec<_>>();
        String::from_utf16(&units).map_err(|_| "UTF-16 文件損毀。")?
    } else {
        std::str::from_utf8(bytes)
            .map_err(|_| "目前只支援 UTF-8／UTF-16 XML。")?
            .trim_start_matches('\u{feff}')
            .to_string()
    };
    if s.contains("<!ENTITY") {
        return Err("不允許自訂或外部 XML 實體。".into());
    }
    if let Some(start) = s.find("<!DOCTYPE") {
        let end = s[start..]
            .find('>')
            .map(|i| i + start + 1)
            .ok_or("DOCTYPE 不完整。")?;
        if s[start..end].contains('[') {
            return Err("不允許自訂 DTD。".into());
        }
        let blank = s[start..end]
            .chars()
            .map(|c| if c == '\n' { '\n' } else { ' ' })
            .collect::<String>();
        s.replace_range(start..end, &blank);
    }
    for (entity, value) in [
        ("nbsp", "&#160;"),
        ("ensp", "&#8194;"),
        ("emsp", "&#8195;"),
        ("thinsp", "&#8201;"),
        ("mdash", "&#8212;"),
        ("ndash", "&#8211;"),
        ("hellip", "&#8230;"),
        ("copy", "&#169;"),
        ("reg", "&#174;"),
        ("trade", "&#8482;"),
        ("lsquo", "&#8216;"),
        ("rsquo", "&#8217;"),
        ("ldquo", "&#8220;"),
        ("rdquo", "&#8221;"),
    ] {
        s = s.replace(&format!("&{entity};"), value);
    }
    roxmltree::Document::parse_with_options(
        &s,
        roxmltree::ParsingOptions {
            nodes_limit: 2_000_000,
            ..Default::default()
        },
    )
    .map_err(|e| format!("XML 無法解析：{e}"))?;
    Ok(s)
}
pub fn parse(s: &str) -> Result<roxmltree::Document<'_>, String> {
    roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 2_000_000,
            ..Default::default()
        },
    )
    .map_err(|e| format!("XML 無法解析：{e}"))
}
