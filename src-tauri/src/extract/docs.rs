use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::extract::text::{normalize, strip_markup, truncate};
use crate::model::Metadata;

const MAX_PDF_BYTES: u64 = 80 * 1024 * 1024;
const EXCERPT_CHARS: usize = 5_000;

pub fn extract_pdf(path: &Path, meta: &mut Metadata) {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_PDF_BYTES {
        return;
    }
    // A malformed PDF can panic inside the parser; a scan must survive it.
    let pages = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_by_pages(path)
    }))
    .ok()
    .and_then(Result::ok);
    let Some(pages) = pages else { return };
    meta.page_count = Some(pages.len() as u32);
    let text = normalize(&pages.join("\n"));
    if text.trim().is_empty() {
        return;
    }
    meta.word_count = Some(text.split_whitespace().count() as u32);
    if let Some(line) = meaningful_heading(&text) {
        meta.title = Some(line);
    }
    meta.excerpt = Some(truncate(&text, EXCERPT_CHARS));
}

pub fn extract_document(path: &Path, ext: &str, meta: &mut Metadata) {
    let Ok(file) = File::open(path) else { return };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return;
    };

    let names: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();

    let mut parts: Vec<String> = Vec::new();
    match ext {
        "docx" | "pages" => {
            if let Some(text) = read_entry(&mut archive, "word/document.xml") {
                parts.push(xml_to_text(&text));
            }
            if let Some(core) = read_entry(&mut archive, "docProps/core.xml") {
                meta.title = extract_xml_tag(&core, "dc:title");
            }
        }
        "pptx" | "key" => {
            let mut slides: Vec<String> = names
                .iter()
                .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
                .cloned()
                .collect();
            slides.sort_by_key(|n| slide_number(n));
            for name in slides {
                if let Some(text) = read_entry(&mut archive, &name) {
                    parts.push(xml_to_text(&text));
                }
            }
        }
        "odt" | "odp" => {
            if let Some(text) = read_entry(&mut archive, "content.xml") {
                parts.push(xml_to_text(&text));
            }
        }
        "xlsx" | "xls" | "numbers" => {
            if let Some(text) = read_entry(&mut archive, "xl/sharedStrings.xml") {
                parts.push(xml_to_text(&text));
            }
        }
        "epub" => {
            let mut docs: Vec<String> = names
                .iter()
                .filter(|n| n.ends_with(".xhtml") || n.ends_with(".html") || n.ends_with(".htm"))
                .cloned()
                .collect();
            docs.sort();
            for name in docs.into_iter().take(8) {
                if let Some(text) = read_entry(&mut archive, &name) {
                    parts.push(strip_markup(&text));
                }
            }
        }
        _ => {}
    }

    let text = normalize(&parts.join("\n"));
    if text.trim().is_empty() {
        return;
    }
    meta.word_count = Some(text.split_whitespace().count() as u32);
    meta.excerpt = Some(truncate(&text, EXCERPT_CHARS));
}

fn read_entry(archive: &mut zip::ZipArchive<File>, name: &str) -> Option<String> {
    let mut entry = archive.by_name(name).ok()?;
    let mut out = String::new();
    entry.read_to_string(&mut out).ok()?;
    Some(out)
}

fn slide_number(name: &str) -> u32 {
    name.rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches("slide")
        .trim_end_matches(".xml")
        .parse()
        .unwrap_or(0)
}

fn xml_to_text(xml: &str) -> String {
    // Preserve paragraph boundaries before throwing away the tags.
    let with_breaks = xml
        .replace("</w:p>", "\n")
        .replace("</a:p>", "\n")
        .replace("</text:p>", "\n")
        .replace("<w:br/>", "\n")
        .replace("<a:br/>", "\n");
    let text = strip_markup(&with_breaks);
    text.replace('\u{00a0}', " ")
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let value = xml[start..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.chars().take(160).collect())
    }
}

fn meaningful_heading(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.len() < 3 || line.len() > 110 {
            continue;
        }
        if line.split_whitespace().count() < 2 {
            continue;
        }
        let lower = line.to_lowercase();
        if ["page ", "confidential", "draft", "untitled"]
            .iter()
            .any(|p| lower.starts_with(p))
        {
            continue;
        }
        return Some(line.to_string());
    }
    None
}
