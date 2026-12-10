use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use base64::Engine;
use serde_json::Value;

use crate::extract::text::truncate;
use crate::model::Metadata;

fn ffprobe_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("ffprobe")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

fn ffmpeg_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

pub fn extract(path: &Path, meta: &mut Metadata) {
    if !ffprobe_available() {
        guess_from_filename(path, meta);
        return;
    }
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output();
    let Ok(output) = output else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let Ok(json) = serde_json::from_slice::<Value>(&output.stdout) else {
        return;
    };

    let format = &json["format"];
    let tags = &format["tags"];
    meta.title = tag(tags, &["title", "TITLE"]).map(|t| truncate(&t, 120));
    meta.artist = tag(tags, &["artist", "ARTIST", "album_artist", "performer"]);
    meta.album = tag(tags, &["album", "ALBUM"]);
    meta.genre = tag(tags, &["genre", "GENRE"]);
    meta.year = tag(tags, &["date", "DATE", "creation_time", "year"])
        .and_then(|v| v.get(0..4).map(|s| s.to_string()))
        .and_then(|y| y.parse::<i32>().ok())
        .filter(|y| (1900..=2100).contains(y));
    meta.duration_secs = format["duration"]
        .as_str()
        .and_then(|d| d.parse::<f64>().ok());
    meta.bitrate_kbps = format["bit_rate"]
        .as_str()
        .and_then(|b| b.parse::<u64>().ok())
        .map(|b| (b / 1000) as u32);

    if let Some(streams) = json["streams"].as_array() {
        for stream in streams {
            if stream["codec_type"].as_str() == Some("video") {
                meta.width = stream["width"].as_u64().map(|v| v as u32);
                meta.height = stream["height"].as_u64().map(|v| v as u32);
                if meta.duration_secs.is_none() {
                    meta.duration_secs = stream["duration"]
                        .as_str()
                        .and_then(|d| d.parse::<f64>().ok());
                }
            }
        }
    }
    if meta.title.is_none() {
        guess_from_filename(path, meta);
    }
}

fn tag(tags: &Value, keys: &[&str]) -> Option<String> {
    let obj = tags.as_object()?;
    for key in keys {
        if let Some(value) = obj.get(*key).and_then(|v| v.as_str()) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn guess_from_filename(path: &Path, meta: &mut Metadata) {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let cleaned = stem.replace(['_', '.'], " ").trim().to_string();
    if !cleaned.is_empty() && meta.title.is_none() {
        meta.title = Some(cleaned);
    }
}

pub fn thumbnail(path: &Path) -> Option<String> {
    if !ffmpeg_available() {
        return None;
    }
    let output = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-ss",
            "00:00:01.000",
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(420,iw)':-2",
            "-f",
            "mjpeg",
            "-q:v",
            "5",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(output.stdout);
    Some(format!("data:image/jpeg;base64,{b64}"))
}
