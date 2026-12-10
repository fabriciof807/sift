//! Turning a description into a safe, tidy filename.
//!
//! These rules are intentionally boring and defensive: filenames are a user
//! interface, and they also cross filesystems (NTFS, APFS, ext4), so no
//! character that any of them reject is allowed through.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::{NamingSettings, NamingStyle};
use crate::model::{FileKind, Metadata};

const MAX_STEM_CHARS: usize = 110;
const MAX_WORDS: usize = 12;

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

const CAMERA_NOISE: &[&str] = &[
    "img",
    "image",
    "dsc",
    "dscn",
    "dscf",
    "pxl",
    "dcim",
    "photo",
    "picture",
    "pic",
    "copy",
    "final",
    "edited",
    "edit",
    "new",
    "scan",
    "scanned",
    "document",
    "doc",
    "file",
    "download",
    "downloaded",
    "untitled",
    "screenshot",
    "screen",
    "shot",
];

/// Convert a human title into a filename stem in the requested style.
pub fn slugify(input: &str, style: NamingStyle) -> String {
    let mut prepared = input.replace(['\'', '’', '‘'], "");
    prepared = prepared.replace('&', " and ");
    let deaccented = deunicode::deunicode(&prepared);

    let mut words: Vec<String> = Vec::new();
    for raw in deaccented.split(|c: char| !c.is_alphanumeric()) {
        let token = raw.trim().to_lowercase();
        if token.is_empty() {
            continue;
        }
        words.push(token);
        if words.len() >= MAX_WORDS {
            break;
        }
    }

    if words.is_empty() {
        return "untitled".to_string();
    }

    let joined = match style {
        NamingStyle::Snake => words.join("_"),
        NamingStyle::Kebab => words.join("-"),
        NamingStyle::Lower => words.join(" "),
        NamingStyle::Title => words
            .iter()
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    };

    truncate_words(&joined, MAX_STEM_CHARS)
}

/// Keep a filename short without cutting a word in half when we can avoid it.
fn truncate_words(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let cut: String = input.chars().take(max).collect();
    let boundary = cut.rfind(['_', '-', ' ']).unwrap_or(cut.len());
    let mut out = cut[..boundary]
        .trim_matches(|c: char| c == '_' || c == '-' || c == ' ')
        .to_string();
    if out.is_empty() {
        out = cut.trim().to_string();
    }
    out
}

/// Defensive cleanup for a stem that came from the user or a model.
pub fn sanitize_stem(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => out.push('_'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    // Collapse whitespace and runs of separators created by removals.
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    let out = out
        .trim()
        .trim_matches(|c: char| c == '.' || c == '-' || c == '_' || c.is_whitespace())
        .to_string();

    // A bare reserved device name is invalid on Windows even with an extension.
    let base = out.split('.').next().unwrap_or("").trim().to_uppercase();
    let mut out = if WINDOWS_RESERVED.contains(&base.as_str()) {
        format!("file_{out}")
    } else {
        out
    };

    if out.is_empty() || out == "." || out == ".." {
        out = "untitled".to_string();
    }

    if out.chars().count() > MAX_STEM_CHARS {
        out = truncate_words(&out, MAX_STEM_CHARS);
    }
    // Windows strips trailing dots and spaces; do it ourselves so previews match.
    out.trim_end_matches(['.', ' ']).to_string()
}

pub fn sanitize_component(input: &str, fallback: &str) -> String {
    let cleaned = sanitize_stem(input);
    if cleaned.is_empty() || cleaned == "untitled" && fallback != "untitled" {
        fallback.to_string()
    } else {
        cleaned
    }
}

pub fn sanitize_ext(ext: &str) -> String {
    let ext = ext.trim().trim_start_matches('.').to_lowercase();
    if ext.is_empty() || ext.len() > 12 || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return String::new();
    }
    ext
}

pub fn join_filename(stem: &str, ext: &str) -> String {
    let ext = sanitize_ext(ext);
    if ext.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{ext}")
    }
}

/// Best-effort year from a tag or an EXIF timestamp.
pub fn year_of(meta: &Metadata) -> Option<i32> {
    if let Some(y) = meta.year {
        if (1900..=2100).contains(&y) {
            return Some(y);
        }
    }
    if let Some(taken) = &meta.taken_at {
        if let Ok(y) = taken.get(0..4).unwrap_or("").parse::<i32>() {
            if (1900..=2100).contains(&y) {
                return Some(y);
            }
        }
    }
    None
}

/// Render the music naming template with the tags read from the file.
pub fn audio_stem(meta: &Metadata, template: &str, style: NamingStyle) -> String {
    let year = year_of(meta).map(|y| y.to_string()).unwrap_or_default();
    let title = tag_component(meta.title.as_deref().unwrap_or(""), style);
    let artist = tag_component(meta.artist.as_deref().unwrap_or(""), style);
    let album = tag_component(meta.album.as_deref().unwrap_or(""), style);
    let track = meta.track.map(|t| format!("{t:02}")).unwrap_or_default();

    let mut out = template.to_string();
    for (token, value) in [
        ("{year}", year.as_str()),
        ("{artist}", artist.as_str()),
        ("{album}", album.as_str()),
        ("{title}", title.as_str()),
        ("{track}", track.as_str()),
    ] {
        out = out.replace(token, value);
    }
    // Collapse separators left behind by missing tags.
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    out = out
        .trim_matches(|c: char| c == '_' || c == '-' || c == '.' || c.is_whitespace())
        .to_string();
    if out.is_empty() {
        out = fallback_title("", FileKind::Audio, meta);
        out = slugify(&out, style);
    }
    sanitize_stem(&out)
}

/// Keep the tag's capitalization, but make its internal spaces match the
/// chosen filename style. Spaces inside a tag look messy next to `_` fields.
fn tag_component(value: &str, style: NamingStyle) -> String {
    if value.trim().is_empty() {
        return String::new();
    }
    let clean = sanitize_stem(value);
    match style {
        NamingStyle::Snake => clean.replace(' ', "_"),
        NamingStyle::Kebab => clean.replace(' ', "-"),
        NamingStyle::Title | NamingStyle::Lower => clean,
    }
}

/// A readable title when the model gave us nothing useful.
pub fn fallback_title(filename: &str, kind: FileKind, meta: &Metadata) -> String {
    if let Some(title) = meta.title.as_deref() {
        if !title.trim().is_empty() {
            return title.trim().to_string();
        }
    }
    if let Some(excerpt) = meta.excerpt.as_deref() {
        if let Some(line) = first_meaningful_line(excerpt) {
            return line;
        }
    }

    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(filename);
    let mut words: Vec<String> = Vec::new();
    for raw in stem.split(|c: char| !c.is_alphanumeric()) {
        let token = raw.trim().to_lowercase();
        if token.len() < 2 || token.len() > 40 {
            continue;
        }
        if CAMERA_NOISE.contains(&token.as_str()) {
            continue;
        }
        if token.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        words.push(token);
        if words.len() >= 6 {
            break;
        }
    }

    if words.len() >= 2 {
        return title_case(&words.join(" "));
    }
    if words.len() == 1 {
        return title_case(&words[0]);
    }
    if let Some(artist) = meta.artist.as_deref() {
        if let Some(title) = meta.title.as_deref() {
            return format!("{artist} - {title}");
        }
    }
    let label = match kind {
        FileKind::Image => "Photo",
        FileKind::Pdf => "Document",
        FileKind::Text => "Text file",
        FileKind::Document => "Document",
        FileKind::Audio => "Audio",
        FileKind::Video => "Video",
        FileKind::Other => "File",
    };
    match year_of(meta) {
        Some(y) => format!("{label} from {y}"),
        None => label.to_string(),
    }
}

fn first_meaningful_line(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.len() < 4 || line.len() > 160 {
            continue;
        }
        let lower = line.to_lowercase();
        if [
            "untitled",
            "page 1",
            "draft",
            "confidential",
            "table of contents",
        ]
        .iter()
        .any(|skip| lower == *skip)
        {
            continue;
        }
        let words = line.split_whitespace().count();
        if words < 2 {
            continue;
        }
        return Some(line.chars().take(120).collect());
    }
    None
}

fn title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut start = true;
    for ch in input.chars() {
        if start && ch.is_alphabetic() {
            out.extend(ch.to_uppercase());
            start = false;
        } else {
            out.push(ch);
            if !ch.is_alphanumeric() {
                start = true;
            }
        }
    }
    out
}

/// Final stem for a suggestion, given the raw title the model returned.
pub fn suggest_stem(
    kind: FileKind,
    title: &str,
    filename: &str,
    meta: &Metadata,
    settings: &NamingSettings,
) -> String {
    let stem = match kind {
        FileKind::Audio => audio_stem(meta, &settings.audio_template, settings.style),
        FileKind::Video => {
            let base = slugify(title, settings.style);
            if let Some(year) = year_of(meta) {
                if !base.starts_with(&year.to_string()) {
                    format!("{year}_{base}")
                } else {
                    base
                }
            } else {
                base
            }
        }
        _ => {
            let mut s = slugify(title, settings.style);
            if s == "untitled" || s.is_empty() {
                s = slugify(&fallback_title(filename, kind, meta), settings.style);
            }
            s
        }
    };
    sanitize_stem(&stem)
}

/// Pick a destination that does not overwrite anything, including names already
/// reserved earlier in the same batch.
pub fn unique_path(dir: &Path, stem: &str, ext: &str, reserved: &mut HashSet<PathBuf>) -> PathBuf {
    let filename = join_filename(stem, ext);
    let candidate = dir.join(&filename);
    let key = candidate.to_string_lossy().to_lowercase();

    if !candidate.exists() && !reserved.contains(&PathBuf::from(&key)) {
        reserved.insert(PathBuf::from(key));
        return candidate;
    }

    for n in 2..=999 {
        let name = if ext_is_empty(ext) {
            format!("{stem} ({n})")
        } else {
            format!("{stem} ({n}).{}", sanitize_ext(ext))
        };
        let candidate = dir.join(name);
        let key = candidate.to_string_lossy().to_lowercase();
        if !candidate.exists() && !reserved.contains(&PathBuf::from(&key)) {
            reserved.insert(PathBuf::from(key));
            return candidate;
        }
    }
    // Astronomically unlikely; keeps the function total.
    dir.join(format!(
        "{stem}_{}.{}",
        uuid::Uuid::new_v4(),
        sanitize_ext(ext)
    ))
}

fn ext_is_empty(ext: &str) -> bool {
    sanitize_ext(ext).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn slugifies_accented_words() {
        assert_eq!(
            slugify("Ação de Graças", NamingStyle::Snake),
            "acao_de_gracas"
        );
        assert_eq!(
            slugify("Café & Croissant", NamingStyle::Kebab),
            "cafe-and-croissant"
        );
        assert_eq!(
            slugify("clouds over lake sunset", NamingStyle::Title),
            "Clouds Over Lake Sunset"
        );
    }

    #[test]
    fn strips_unsafe_characters() {
        assert_eq!(sanitize_stem("../../etc/passwd"), "etc_passwd");
        assert_eq!(sanitize_stem("a:b*c?d\"e<f>g|h"), "a_b_c_d_e_f_g_h");
        assert_eq!(sanitize_stem("CON"), "file_CON");
        assert_eq!(sanitize_stem("  hello...  "), "hello");
        assert_eq!(sanitize_stem(""), "untitled");
    }

    #[test]
    fn title_falls_back_to_meaningful_words() {
        let meta = Metadata::default();
        let title = fallback_title("IMG_2048.jpg", FileKind::Image, &meta);
        assert_eq!(title, "Photo");
        let title = fallback_title("lake_trip_02.jpg", FileKind::Image, &meta);
        assert_eq!(title, "Lake Trip");
        let title = fallback_title("archive (1).zip", FileKind::Other, &meta);
        assert_eq!(title, "Archive");
    }

    #[test]
    fn audio_template_skips_missing_tags() {
        let meta = Metadata {
            title: Some("Midnight Drive".into()),
            artist: Some("Neon Harbor".into()),
            album: Some("City Lights".into()),
            year: Some(2024),
            ..Default::default()
        };
        assert_eq!(
            audio_stem(&meta, "{year}_{artist}_{album}_{title}", NamingStyle::Snake),
            "2024_Neon_Harbor_City_Lights_Midnight_Drive"
        );
        let no_year = Metadata {
            year: None,
            ..meta.clone()
        };
        assert_eq!(
            audio_stem(
                &no_year,
                "{year}_{artist}_{album}_{title}",
                NamingStyle::Snake
            ),
            "Neon_Harbor_City_Lights_Midnight_Drive"
        );
        let no_album = Metadata {
            album: None,
            year: None,
            ..meta.clone()
        };
        assert_eq!(
            audio_stem(
                &no_album,
                "{year}_{artist}_{album}_{title}",
                NamingStyle::Snake
            ),
            "Neon_Harbor_Midnight_Drive"
        );
    }

    #[test]
    fn unique_paths_do_not_collide() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("x.jpg"), b"1").unwrap();
        let mut reserved = HashSet::new();
        let p1 = unique_path(dir.path(), "x", "jpg", &mut reserved);
        assert_eq!(p1.file_name().unwrap(), "x (2).jpg");
        let p2 = unique_path(dir.path(), "x", "jpg", &mut reserved);
        assert_eq!(p2.file_name().unwrap(), "x (3).jpg");
    }

    #[test]
    fn suggestions_stay_safe_and_short() {
        let meta = Metadata::default();
        let settings = NamingSettings::default();
        let stem = suggest_stem(
            FileKind::Image,
            "a very long description of an image with many many words that should be truncated nicely without cutting words",
            "IMG_1.jpg",
            &meta,
            &settings,
        );
        assert!(stem.chars().count() <= MAX_STEM_CHARS);
        assert!(!stem.contains('/'));
    }
}
