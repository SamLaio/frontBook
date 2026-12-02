use cssparser::{Delimiter, ParseError, Parser, Token};
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
struct Rule {
    selector: String,
    values: Vec<(String, String, bool)>,
}
#[derive(Default)]
pub struct Styles {
    rules: Vec<Rule>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Computed {
    pub font: f64,
    pub line: f64,
    pub spacing: f64,
    pub indent: f64,
    pub vertical: bool,
    pub unsupported_direction: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub tcy: bool,
}
impl Default for Computed {
    fn default() -> Self {
        Self {
            font: 20.,
            line: 1.9,
            spacing: 1.,
            indent: 0.,
            vertical: false,
            unsupported_direction: false,
            bold: false,
            italic: false,
            underline: false,
            tcy: false,
        }
    }
}
fn declarations(text: &str) -> Vec<(String, String, bool)> {
    let mut p = Parser::new(text);
    let mut out = vec![];
    while !p.is_exhausted() {
        let result: Result<(), ParseError<()>> = p.parse_until_after(Delimiter::Semicolon, |p| {
            let key = p.expect_ident()?.to_ascii_lowercase();
            p.expect_colon()?;
            let start = p.position();
            while p.next().is_ok() {}
            let value = p.slice_from(start).trim().to_string();
            let important = value.to_ascii_lowercase().ends_with("!important");
            let value = if important {
                value[..value.len() - 10].trim().to_string()
            } else {
                value
            };
            if key == "margin" {
                let parts = value.split_whitespace().collect::<Vec<_>>();
                if !parts.is_empty() && parts.len() <= 4 {
                    out.push((
                        "margin-bottom".into(),
                        parts[if parts.len() > 2 { 2 } else { 0 }].into(),
                        important,
                    ));
                }
            } else {
                out.push((key, value, important));
            }
            Ok(())
        });
        if result.is_err() {
            let _ = p.next();
        }
    }
    out
}
fn specificity(selector: &str, node: roxmltree::Node) -> Option<u32> {
    let selector = selector.trim();
    if selector.is_empty()
        || selector
            .chars()
            .any(|c| c.is_whitespace() || "[]:>+~()".contains(c))
    {
        return None;
    }
    let split = selector.find(['.', '#']).unwrap_or(selector.len());
    let tag = &selector[..split];
    if !tag.is_empty() && tag != "*" && tag != node.tag_name().name() {
        return None;
    }
    let mut score = if tag.is_empty() || tag == "*" { 0 } else { 1 };
    let mut rest = &selector[split..];
    while !rest.is_empty() {
        let kind = rest.as_bytes()[0];
        rest = &rest[1..];
        let end = rest.find(['.', '#']).unwrap_or(rest.len());
        let name = &rest[..end];
        if name.is_empty() {
            return None;
        }
        if kind == b'#' {
            if node.attribute("id") != Some(name) {
                return None;
            }
            score += 100;
        } else {
            if !node
                .attribute("class")
                .is_some_and(|c| c.split_whitespace().any(|c| c == name))
            {
                return None;
            }
            score += 10;
        }
        rest = &rest[end..];
    }
    Some(score)
}
impl Styles {
    pub fn add(&mut self, text: &str) {
        let mut p = Parser::new(text);
        let mut start = p.position();
        while !p.is_exhausted() {
            let before = p.position();
            let Ok(token) = p.next_including_whitespace_and_comments().cloned() else {
                break;
            };
            if matches!(token, Token::Comment(_) | Token::WhiteSpace(_))
                && p.slice(start..before).trim().is_empty()
            {
                start = p.position();
                continue;
            }
            if let Token::CurlyBracketBlock = token {
                let selectors = p.slice(start..before).trim().to_string();
                let mut body = String::new();
                let parsed: Result<(), ParseError<()>> = p.parse_nested_block(|p| {
                    let start = p.position();
                    while p.next().is_ok() {}
                    body = p.slice_from(start).to_string();
                    Ok(())
                });
                if parsed.is_ok() && !selectors.starts_with('@') {
                    let values = declarations(&body);
                    for (key, value, _) in &values {
                        if key == "content" && !matches!(value.as_str(), "none" | "normal" | "\"\"")
                        {
                            self.warnings
                                .push("CSS 偽元素的必要內容無法轉成可編輯文字。".into());
                        }
                        if ![
                            "font-size",
                            "line-height",
                            "text-indent",
                            "margin-bottom",
                            "margin-block-end",
                            "writing-mode",
                            "-epub-writing-mode",
                            "font-weight",
                            "font-style",
                            "text-decoration",
                            "text-decoration-line",
                            "text-combine-upright",
                            "-webkit-text-combine",
                        ]
                        .contains(&key.as_str())
                        {
                            self.warnings
                                .push(format!("未完整還原樣式：{key}: {value}"));
                        }
                    }
                    for selector in selectors.split(',') {
                        let selector = selector.trim();
                        if selector.contains([' ', ':', '>', '[', '+', '~']) {
                            self.warnings
                                .push(format!("未還原複雜選擇器：{}", selector.trim()));
                            continue;
                        }
                        self.rules.push(Rule {
                            selector: selector.trim().into(),
                            values: values.clone(),
                        });
                    }
                } else {
                    self.warnings.push(format!("未還原樣式規則：{selectors}"));
                }
                start = p.position();
            } else if matches!(token, Token::Semicolon) {
                start = p.position();
            }
        }
    }
    pub fn apply(&self, node: roxmltree::Node, parent: &Computed) -> Computed {
        let mut values: BTreeMap<String, ((bool, u32, usize), String)> = BTreeMap::new();
        for (index, rule) in self.rules.iter().enumerate() {
            if let Some(score) = specificity(&rule.selector, node) {
                for (key, value, important) in &rule.values {
                    let rank = (*important, score, index);
                    if values.get(key).is_none_or(|(old, _)| rank >= *old) {
                        values.insert(key.clone(), (rank, value.clone()));
                    }
                }
            }
        }
        for (key, value, important) in declarations(node.attribute("style").unwrap_or("")) {
            let rank = (important, 1000, usize::MAX);
            if values.get(&key).is_none_or(|(old, _)| rank >= *old) {
                values.insert(key, (rank, value));
            }
        }
        let mut c = parent.clone();
        c.spacing = 1.;
        c.tcy = false;
        for key in [
            "font-size",
            "line-height",
            "text-indent",
            "margin-bottom",
            "margin-block-end",
            "writing-mode",
            "-epub-writing-mode",
            "font-weight",
            "font-style",
            "text-decoration",
            "text-decoration-line",
            "text-combine-upright",
            "-webkit-text-combine",
        ] {
            let Some((_, value)) = values.get(key) else {
                continue;
            };
            match key {
                "font-size" => {
                    if let Some(n) = length(value, parent.font) {
                        c.font = n;
                    }
                }
                "line-height" => {
                    if let Ok(n) = value.parse::<f64>() {
                        c.line = n;
                    } else if let Some(n) = length(value, c.font) {
                        c.line = n / c.font;
                    }
                }
                "text-indent" => {
                    if let Some(n) = if value.ends_with('%') {
                        None
                    } else {
                        length(value, c.font)
                    } {
                        c.indent = n / c.font;
                    }
                }
                "margin-bottom" | "margin-block-end" => {
                    if let Some(n) = if value.ends_with('%') {
                        None
                    } else {
                        length(value, c.font)
                    } {
                        c.spacing = n / c.font;
                    }
                }
                "writing-mode" | "-epub-writing-mode" => {
                    c.unsupported_direction = !matches!(
                        value.as_str(),
                        "horizontal-tb" | "lr-tb" | "vertical-rl" | "tb-rl"
                    );
                    c.vertical = matches!(value.as_str(), "vertical-rl" | "tb-rl")
                }
                "font-weight" => {
                    c.bold = matches!(value.as_str(), "bold" | "bolder")
                        || value.parse::<u32>().is_ok_and(|n| n >= 600)
                }
                "font-style" => c.italic = matches!(value.as_str(), "italic" | "oblique"),
                "text-decoration" | "text-decoration-line" => {
                    c.underline = value.split_whitespace().any(|v| v == "underline")
                }
                "text-combine-upright" | "-webkit-text-combine" => {
                    c.tcy = matches!(value.as_str(), "all" | "digits" | "horizontal")
                }
                _ => {}
            }
        }
        c
    }
}
fn length(value: &str, parent: f64) -> Option<f64> {
    if value == "0" {
        Some(0.)
    } else if let Some(v) = value.strip_suffix("pt") {
        v.parse::<f64>().ok().map(|n| n * 96. / 72.)
    } else if let Some(v) = value.strip_suffix("px") {
        v.parse().ok()
    } else if let Some(v) = value.strip_suffix("rem") {
        v.parse::<f64>().ok().map(|n| n * 20.)
    } else if let Some(v) = value.strip_suffix("em") {
        v.parse::<f64>().ok().map(|n| n * parent)
    } else if let Some(v) = value.strip_suffix('%') {
        v.parse::<f64>().ok().map(|n| n * parent / 100.)
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cascade() {
        let d = roxmltree::Document::parse(
            "<p id='p' class='body' style='text-indent:1em;font-size:24px'>字</p>",
        )
        .unwrap();
        let mut s = Styles::default();
        s.add("p{font-size:16px}.body{text-indent:2em!important}#p{text-indent:3em}");
        let c = s.apply(d.root_element(), &Computed::default());
        assert_eq!(c.font, 24.);
        assert_eq!(c.indent, 2.);
    }
}
