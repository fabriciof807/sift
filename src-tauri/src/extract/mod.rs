//! Reading what is actually inside a file — metadata first, text where the
//! format allows it, and always bounded so a 2 GB download cannot stall a scan.

mod audio;
mod docs;
mod image;
mod text;
mod video;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::model::{FileKind, Metadata};

pub struct Extracted {
    pub metadata: Metadata,
    pub signature: String,
}

pub fn extract(path: &Path, size: u64, modified_ms: i64) -> Extracted {
    let ext = extension(path);
    let kind = detect_kind(path, &ext);
    let mut metadata = Metadata {
        mime: Some(mime_for(kind, &ext).to_string()),
        ..Default::default()
    };

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match kind {
        FileKind::Image => image::extract(path, &mut metadata),
        FileKind::Pdf => docs::extract_pdf(path, &mut metadata),
        FileKind::Document => docs::extract_document(path, &ext, &mut metadata),
        FileKind::Text => text::extract(path, &ext, &mut metadata),
        FileKind::Audio => audio::extract(path, &mut metadata),
        FileKind::Video => video::extract(path, &mut metadata),
        FileKind::Other => {}
    }));
    if result.is_err() {
        eprintln!("[sift] extraction panicked for {}", path.display());
    }

    Extracted {
        metadata,
        signature: signature(path, size, modified_ms),
    }
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn detect_kind(path: &Path, ext: &str) -> FileKind {
    match ext {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "heic" | "heif"
        | "avif" | "jfif" | "raw" | "cr2" | "nef" | "arw" | "dng" => FileKind::Image,
        "pdf" => FileKind::Pdf,
        "txt" | "md" | "markdown" | "rst" | "csv" | "tsv" | "log" | "json" | "yaml" | "yml"
        | "toml" | "xml" | "html" | "htm" | "rtf" | "srt" | "vtt" | "ini" | "cfg" | "tex" => {
            FileKind::Text
        }
        "docx" | "doc" | "odt" | "pptx" | "ppt" | "odp" | "xlsx" | "xls" | "ods" | "epub"
        | "pages" | "key" | "numbers" => FileKind::Document,
        "mp3" | "flac" | "m4a" | "aac" | "ogg" | "oga" | "opus" | "wav" | "wma" | "aiff"
        | "aif" | "amr" | "mid" | "midi" | "ape" | "wv" => FileKind::Audio,
        "mp4" | "m4v" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "flv" | "mpg" | "mpeg" | "3gp"
        | "ogv" | "ts" | "mts" => FileKind::Video,
        _ => sniff(path).unwrap_or(FileKind::Other),
    }
}

/// Read a small header and recognize common formats with a missing extension.
fn sniff(path: &Path) -> Option<FileKind> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 512];
    let read = file.read(&mut buf).ok()?;
    let b = &buf[..read];
    if b.len() < 4 {
        return None;
    }
    if b.starts_with(b"%PDF-") {
        return Some(FileKind::Pdf);
    }
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(b"\x89PNG") || b.starts_with(b"GIF8") {
        return Some(FileKind::Image);
    }
    if b.starts_with(b"BM") && read > 14 {
        return Some(FileKind::Image);
    }
    if b.starts_with(b"RIFF") && read > 12 {
        return match &b[8..12] {
            b"WEBP" => Some(FileKind::Image),
            b"AVI " => Some(FileKind::Video),
            b"WAVE" => Some(FileKind::Audio),
            _ => None,
        };
    }
    if b.starts_with(b"ID3")
        || b.starts_with(b"fLaC")
        || b.starts_with(b"OggS")
        || b.starts_with(b"MThd")
    {
        return Some(FileKind::Audio);
    }
    if b.starts_with(b"\x1aE\xdf\xa3") {
        return Some(FileKind::Video);
    }
    if read > 12 && &b[4..8] == b"ftyp" {
        let brand = &b[8..12];
        return if brand.starts_with(b"M4A") || brand.starts_with(b"M4B") {
            Some(FileKind::Audio)
        } else {
            Some(FileKind::Video)
        };
    }
    None
}

pub fn mime_for(kind: FileKind, ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/aac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        _ => match kind {
            FileKind::Image => "image/jpeg",
            FileKind::Pdf => "application/pdf",
            FileKind::Text => "text/plain",
            FileKind::Audio => "audio/mpeg",
            FileKind::Video => "video/mp4",
            _ => "application/octet-stream",
        },
    }
}

/// A cheap content fingerprint. Bounded to 512 KB so scans stay snappy, while
/// still catching edits to the head or tail of a file.
pub fn signature(path: &Path, size: u64, modified_ms: i64) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size.to_le_bytes());
    hasher.update(&modified_ms.to_le_bytes());
    if let Ok(mut file) = File::open(path) {
        let mut head = vec![0u8; 256 * 1024];
        if let Ok(n) = file.read(&mut head) {
            hasher.update(&head[..n]);
        }
        if size > 512 * 1024 {
            let _ = file.seek(SeekFrom::End(-(256 * 1024)));
            let mut tail = vec![0u8; 256 * 1024];
            if let Ok(n) = file.read(&mut tail) {
                hasher.update(&tail[..n]);
            }
        }
    }
    hasher.finalize().to_hex().to_string()
}

/// Base64 data URL for the preview thumbnail. Generated lazily by the UI.
pub fn thumbnail(path: &Path, kind: FileKind) -> Option<String> {
    match kind {
        FileKind::Image => image::thumbnail(path),
        FileKind::Audio => audio::thumbnail(path),
        FileKind::Video => video::thumbnail(path),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_by_extension_and_magic() {
        assert_eq!(detect_kind(Path::new("a.JPG"), "jpg"), FileKind::Image);
        assert_eq!(detect_kind(Path::new("a.pdf"), "pdf"), FileKind::Pdf);
        assert_eq!(detect_kind(Path::new("a.flac"), "flac"), FileKind::Audio);
        assert_eq!(detect_kind(Path::new("a.docx"), "docx"), FileKind::Document);
    }
}
