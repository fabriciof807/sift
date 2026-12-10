use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::model::Metadata;

const MAX_BYTES: u64 = 128 * 1024;
const EXCERPT_CHARS: usize = 4_000;

pub fn extract(path: &Path, ext: &str, meta: &mut Metadata) {
    let Some(raw) = read_bounded(path, MAX_BYTES) else {
        return;
    };
    let decoded = decode(&raw);
    if decoded.trim().is_empty() {
        return;
    }
    let cleaned = match ext {
        "html" | "htm" | "xml" => strip_markup(&decoded),
        "rtf" => strip_rtf(&decoded),
        "md" | "markdown" => strip_markdown(&decoded),
        _ => decoded,
    };
    let cleaned = normalize(&cleaned);
    if cleaned.trim().is_empty() {
        return;
    }
    meta.word_count = Some(cleaned.split_whitespace().count() as u32);
    if let Some(first) = cleaned.lines().find(|l| l.trim().len() > 3) {
        let candidate = first.trim().trim_start_matches('#').trim();
        if candidate.len() <= 120 {
            meta.title = Some(candidate.to_string());
        }
    }
    meta.excerpt = Some(truncate(&cleaned, EXCERPT_CHARS));
}

pub fn read_bounded(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(max).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    Some(buf)
}

pub fn decode(raw: &[u8]) -> String {
    // UTF-16 BOMs are common for text exported on Windows.
    if raw.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if raw.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => String::from_utf8_lossy(raw).to_string(),
    }
}

pub fn strip_markup(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut in_script = false;
    let lower = input.to_lowercase();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = input[i..].chars().next().unwrap();
        if !in_tag && ch == '<' {
            // Skip script/style bodies entirely.
            let rest = &lower[i..];
            if rest.starts_with("<script") || rest.starts_with("<style") {
                in_script = true;
            }
            if in_script && (rest.starts_with("</script") || rest.starts_with("</style")) {
                in_script = false;
            }
            in_tag = true;
            i += ch.len_utf8();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                out.push(' ');
            }
            i += ch.len_utf8();
            continue;
        }
        if !in_script {
            out.push(ch);
        }
        i += ch.len_utf8();
    }
    decode_entities(&out)
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn strip_rtf(input: &str) -> String {
    let re = regex::Regex::new(r"\\[a-zA-Z]+-?\d* ?|[{}]").unwrap();
    let without = re.replace_all(input, " ");
    without.replace("\\'", " ")
}

fn strip_markdown(input: &str) -> String {
    let mut out = String::new();
    for line in input.lines() {
        let line = line.trim_start_matches('#').trim();
        let line = line.trim_start_matches(['-', '*', '>']).trim();
        if line.starts_with("```") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

pub fn normalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0;
    for line in input.lines() {
        let clean: String = line.chars().filter(|c| *c != '\0').collect();
        let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push_str(&clean);
        out.push('\n');
    }
    out.trim().to_string()
}

pub fn truncate(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    let cut: String = input.chars().take(max_chars).collect();
    match cut.rfind(char::is_whitespace) {
        Some(idx) if idx > max_chars / 2 => format!("{}…", cut[..idx].trim_end()),
        _ => format!("{}…", cut.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_html_and_scripts() {
        let html = "<html><style>x{}</style><body><h1>Hello</h1><script>bad()</script><p>World &amp; co</p></body></html>";
        let text = strip_markup(html);
        assert!(text.contains("Hello"));
        assert!(text.contains("World & co"));
        assert!(!text.contains("bad()"));
        assert!(!text.contains("x{}"));
    }

    #[test]
    fn decodes_utf16() {
        let mut raw = vec![0xFF, 0xFE];
        for unit in "héllo".encode_utf16() {
            raw.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode(&raw), "héllo");
    }
}
