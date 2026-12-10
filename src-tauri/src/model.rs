//! Types shared between the Rust core and the React UI.
//!
//! Everything here is serialized with camelCase keys so the frontend can use
//! idiomatic TypeScript without a mapping layer.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Image,
    Pdf,
    Text,
    Document,
    Audio,
    Video,
    Other,
}

impl FileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FileKind::Image => "image",
            FileKind::Pdf => "pdf",
            FileKind::Text => "text",
            FileKind::Document => "document",
            FileKind::Audio => "audio",
            FileKind::Video => "video",
            FileKind::Other => "other",
        }
    }

    pub fn is_media(self) -> bool {
        matches!(self, FileKind::Image | FileKind::Audio | FileKind::Video)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Metadata {
    /// Embedded title (audio/video tags, document title).
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub duration_secs: Option<f64>,
    pub bitrate_kbps: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Local EXIF timestamp, `YYYY-MM-DD HH:MM`.
    pub taken_at: Option<String>,
    pub camera: Option<String>,
    pub gps: Option<Gps>,
    pub page_count: Option<u32>,
    pub word_count: Option<u32>,
    /// Bounded text used for prompting and the UI's "what Sift read" panel.
    pub excerpt: Option<String>,
    pub mime: Option<String>,
    /// Coarse color stats used by the offline heuristic and the UI swatch.
    pub palette: Option<Palette>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub brightness: f32,
    pub saturation: f32,
    pub green_ratio: f32,
    pub blue_ratio: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Gps {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileItem {
    pub id: String,
    pub path: String,
    pub rel_path: String,
    pub name: String,
    pub ext: String,
    pub kind: FileKind,
    pub size: u64,
    /// Milliseconds since the Unix epoch.
    pub modified_ms: i64,
    pub metadata: Metadata,
    pub analysis: Option<Analysis>,
    /// Stable content signature used for cache lookups.
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// Human-facing title, e.g. "Clouds over a lake at sunset".
    pub title: String,
    /// Suggested filename stem (no extension), already styled.
    pub stem: String,
    pub category: String,
    /// One sentence describing what was seen / why this name.
    pub description: String,
    pub confidence: f32,
    pub tags: Vec<String>,
    /// "llamacpp", "ollama", "heuristic", ...
    pub engine: String,
    pub model: String,
    pub needs_review: bool,
    /// Non-fatal note, e.g. "AI unavailable, named from metadata".
    pub warning: Option<String>,
    /// True when this result came from the local cache.
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub root: String,
    pub items: Vec<FileItem>,
    pub skipped: usize,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyItem {
    pub id: String,
    pub stem: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovedFile {
    pub id: String,
    pub from: String,
    pub to: String,
    pub rel_to: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedFile {
    pub id: String,
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub batch_id: Option<String>,
    pub moved: Vec<MovedFile>,
    pub skipped: usize,
    pub failed: Vec<FailedFile>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoReport {
    pub batch_id: Option<String>,
    pub restored: Vec<MovedFile>,
    pub failed: Vec<FailedFile>,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub job_id: String,
    pub id: String,
    /// queued | analyzing | ready | error | cancelled
    pub state: String,
    pub analysis: Option<Analysis>,
    pub error: Option<String>,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub ok: bool,
    pub message: String,
    pub models: Vec<ModelInfo>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
    pub vision: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStats {
    pub decisions: u64,
    pub batches: u64,
    pub undoable: u64,
    pub cached_analyses: u64,
    pub top_categories: Vec<CategoryCount>,
    pub recent: Vec<MemoryExample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub category: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StemUpdate {
    pub id: String,
    pub stem: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryExample {
    pub kind: FileKind,
    pub original_name: String,
    pub final_stem: String,
    pub category: String,
    pub accepted_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub data_dir: String,
    pub config_path: String,
    pub provider_label: String,
    pub ffprobe: bool,
}

/// Hint passed to providers, derived from accepted past decisions.
#[derive(Debug, Clone, Default)]
pub struct MemoryHints {
    pub examples: Vec<MemoryExample>,
    pub category_counts: Vec<CategoryCount>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_camel_case() {
        let item = FileItem {
            id: "x".into(),
            path: "/tmp/x".into(),
            rel_path: "x".into(),
            name: "x".into(),
            ext: "jpg".into(),
            kind: FileKind::Image,
            size: 1,
            modified_ms: 0,
            metadata: Metadata::default(),
            analysis: None,
            signature: "sig".into(),
        };
        let json = serde_json::to_value(&item).unwrap();
        assert_eq!(json["relPath"], "x");
        assert_eq!(json["kind"], "image");
    }
}
