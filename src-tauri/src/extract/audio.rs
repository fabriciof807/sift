use std::path::Path;

use base64::Engine;
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};

use crate::model::Metadata;

pub fn extract(path: &Path, meta: &mut Metadata) {
    let Ok(tagged) = lofty::read_from_path(path) else {
        guess_from_filename(path, meta);
        return;
    };

    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    if let Some(tag) = tag {
        meta.title = tag
            .title()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        meta.artist = tag
            .artist()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        meta.album = tag
            .album()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        meta.genre = tag
            .genre()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        meta.year = tag
            .year()
            .map(|y| y as i32)
            .filter(|y| (1900..=2100).contains(y));
        meta.track = tag.track();
    }

    let properties = tagged.properties();
    let duration = properties.duration();
    if !duration.is_zero() {
        meta.duration_secs = Some(duration.as_secs_f64());
    }
    meta.bitrate_kbps = properties
        .audio_bitrate()
        .or_else(|| properties.overall_bitrate());

    if meta.title.is_none() {
        guess_from_filename(path, meta);
    }
}

/// "Artist - Title.mp3" is still the most common naming convention in the wild.
pub fn guess_from_filename(path: &Path, meta: &mut Metadata) {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let cleaned = stem.replace('_', " ");
    if let Some((artist, title)) = cleaned.split_once(" - ") {
        if meta.artist.is_none() && artist.trim().len() >= 2 {
            meta.artist = Some(artist.trim().to_string());
        }
        if meta.title.is_none() && title.trim().len() >= 2 {
            meta.title = Some(title.trim().to_string());
        }
    }
}

pub fn thumbnail(path: &Path) -> Option<String> {
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let picture = tag.pictures().first()?;
    let img = image::load_from_memory(picture.data()).ok()?;
    let thumb = img.thumbnail(360, 360);
    let rgb = thumb.to_rgb8();
    let mut buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 78);
    encoder.encode_image(&rgb).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(buf);
    Some(format!("data:image/jpeg;base64,{b64}"))
}
