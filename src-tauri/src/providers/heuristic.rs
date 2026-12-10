//! The always-available offline fallback.
//!
//! It is deliberately labelled as a heuristic, not AI: it uses readable text,
//! embedded tags, EXIF, dimensions and a coarse color histogram. It gives a
//! useful first pass with zero setup, and learns the user's category habits.

use std::collections::HashMap;

use super::{analysis_from_suggestion, AiSuggestion, AnalyzeRequest};
use crate::model::{Analysis, FileKind, MemoryHints, Metadata};
use crate::naming;
use crate::taxonomy;

pub fn suggest(request: &AnalyzeRequest) -> Analysis {
    let (title, category, description, mut confidence) = build(request);
    let mut description = description;

    // Repeated accepted decisions form a gentle prior when the file itself is
    // ambiguous. We only override weak guesses.
    if confidence < 0.55 {
        if let Some(learned) = learned_category(&request.hints) {
            if !learned.eq_ignore_ascii_case(&category) {
                description = format!(
                    "{} Matches the category you usually pick for this kind of file.",
                    description.trim_end_matches('.')
                );
                confidence = (confidence + 0.08).min(0.6);
                return finish(request, title, learned, description, confidence);
            }
        }
    }

    finish(request, title, category, description, confidence)
}

fn finish(
    request: &AnalyzeRequest,
    title: String,
    category: String,
    description: String,
    confidence: f32,
) -> Analysis {
    let suggestion = AiSuggestion {
        title,
        category,
        description,
        confidence,
        tags: Vec::new(),
    };
    analysis_from_suggestion(request, suggestion, &request.settings.provider, None)
}

fn build(request: &AnalyzeRequest) -> (String, String, String, f32) {
    let kind = request.kind;
    let name = request.filename.to_lowercase();
    let meta = &request.metadata;

    match kind {
        FileKind::Image => image(request, &name, meta),
        FileKind::Audio => audio(meta, &name),
        FileKind::Video => video(meta, &name),
        FileKind::Pdf | FileKind::Text | FileKind::Document => document(request, &name, meta),
        FileKind::Other => (
            naming::fallback_title(&request.filename, kind, meta),
            "Other".to_string(),
            "Unrecognized format; named from the filename and metadata.".to_string(),
            0.25,
        ),
    }
}

fn image(request: &AnalyzeRequest, name: &str, meta: &Metadata) -> (String, String, String, f32) {
    let title = naming::fallback_title(&request.filename, FileKind::Image, meta);
    let has_camera = meta.camera.is_some();
    let megapixels = meta.width.unwrap_or(0) as f32 * meta.height.unwrap_or(0) as f32;

    if name.contains("screenshot") || name.contains("screen shot") || name.contains("captura") {
        let date = meta
            .taken_at
            .as_deref()
            .map(|d| d.get(0..10).unwrap_or(d))
            .map(str::to_string)
            .or_else(|| date_from_filename(&request.filename))
            .unwrap_or_default();
        let title = if date.is_empty() {
            "Screenshot".to_string()
        } else {
            format!("Screenshot {date}")
        };
        return (
            title,
            "Screenshots".to_string(),
            "Filename indicates a screen capture.".to_string(),
            0.65,
        );
    }
    if name.contains("receipt") || name.contains("recibo") {
        return (
            title,
            "Receipts".to_string(),
            "Filename indicates a receipt image.".to_string(),
            0.5,
        );
    }
    if name.contains("invoice") || name.contains("fatura") || name.contains("boleto") {
        return (
            title,
            "Finance".to_string(),
            "Filename indicates a financial document.".to_string(),
            0.5,
        );
    }
    if name.contains("scan") || (!has_camera && megapixels > 0.0 && name.contains("doc")) {
        return (
            title,
            "Scans".to_string(),
            "Looks like a scanned document rather than a photo.".to_string(),
            0.45,
        );
    }

    if let Some(palette) = meta.palette {
        let nature =
            palette.green_ratio > 0.28 || (palette.blue_ratio > 0.32 && palette.brightness > 0.25);
        if nature {
            let visual = if palette.green_ratio > palette.blue_ratio {
                "green outdoor scene"
            } else {
                "blue sky or water"
            };
            let title = if title == "Photo" {
                naming::fallback_title(&request.filename, FileKind::Image, meta)
            } else {
                title
            };
            let title = if title == "Photo" {
                if palette.blue_ratio > 0.32 {
                    "Blue sky and water".to_string()
                } else {
                    "Green outdoor scene".to_string()
                }
            } else {
                title
            };
            return (
                title,
                "Nature".to_string(),
                format!("Dominant {visual} tones suggest an outdoor scene."),
                0.45,
            );
        }
    }

    let description = if has_camera {
        format!(
            "No vision model configured; using the camera metadata{}.",
            meta.taken_at
                .as_deref()
                .map(|d| format!(" and the date ({})", d.get(0..10).unwrap_or(d)))
                .unwrap_or_default()
        )
    } else {
        "No vision model configured; naming from the filename and image metadata.".to_string()
    };
    (
        title,
        "Photos".to_string(),
        description,
        if has_camera { 0.4 } else { 0.3 },
    )
}

fn audio(meta: &Metadata, name: &str) -> (String, String, String, f32) {
    let genre = meta.genre.as_deref().unwrap_or("").to_lowercase();
    let category =
        if genre.contains("podcast") || genre.contains("spoken") || name.contains("podcast") {
            "Podcasts"
        } else if genre.contains("audiobook") || genre.contains("audio book") {
            "Audiobooks"
        } else {
            "Music"
        };
    let title = meta
        .title
        .clone()
        .or_else(|| meta.album.clone())
        .unwrap_or_else(|| "Audio recording".to_string());

    let has_artist = meta.artist.is_some();
    let description = if has_artist {
        format!(
            "Embedded tags: {}{}{}.",
            meta.artist.as_deref().unwrap_or(""),
            meta.album
                .as_deref()
                .map(|a| format!(" — {a}"))
                .unwrap_or_default(),
            meta.year.map(|y| format!(" ({y})")).unwrap_or_default()
        )
    } else {
        "No embedded artist tag; using the filename and audio properties.".to_string()
    };
    let confidence = if has_artist {
        0.82
    } else if meta.title.is_some() {
        0.6
    } else {
        0.3
    };
    (title, category.to_string(), description, confidence)
}

fn video(meta: &Metadata, name: &str) -> (String, String, String, f32) {
    let short = meta.duration_secs.map(|d| d < 90.0).unwrap_or(false);
    let category = if short || name.contains("clip") || name.contains("trailer") {
        "Clips"
    } else {
        "Videos"
    };
    let title = meta.title.clone().unwrap_or_else(|| "Video".to_string());
    let description = match meta.duration_secs {
        Some(d) => format!("Read video metadata ({:.0}s).", d),
        None => "No video tags available; named from the filename.".to_string(),
    };
    let confidence = if meta.duration_secs.is_some() {
        0.55
    } else {
        0.3
    };
    (title, category.to_string(), description, confidence)
}

fn document(
    request: &AnalyzeRequest,
    name: &str,
    meta: &Metadata,
) -> (String, String, String, f32) {
    let excerpt = meta.excerpt.as_deref().unwrap_or("");
    let haystack = format!("{name}\n{excerpt}");
    let category = taxonomy::guess_from_text(request.kind, &haystack).to_string();
    let title = if category == "Finance" {
        invoice_title(excerpt)
            .unwrap_or_else(|| naming::fallback_title(&request.filename, request.kind, meta))
    } else {
        naming::fallback_title(&request.filename, request.kind, meta)
    };
    let words = meta.word_count.unwrap_or(0);
    let (description, confidence) = if words > 0 {
        (
            format!("Read {words} words from the document and inferred the category from them."),
            if words > 40 { 0.58 } else { 0.45 },
        )
    } else {
        (
            "No extractable text; named from the filename and metadata.".to_string(),
            0.3,
        )
    };
    (title, category, description, confidence)
}

fn invoice_title(excerpt: &str) -> Option<String> {
    let lower = excerpt.to_lowercase();
    if !lower.contains("invoice") && !lower.contains("receipt") {
        return None;
    }
    let mut fallback = None;
    for line in excerpt.lines() {
        let line = line.trim();
        if line.len() < 4 || line.len() > 100 {
            continue;
        }
        let lower_line = line.to_lowercase();
        if lower_line.contains("invoice") || lower_line.contains("receipt") {
            if line.contains('#') || line.chars().any(|c| c.is_ascii_digit()) {
                return Some(line.chars().take(60).collect());
            }
            fallback.get_or_insert_with(|| line.to_string());
        }
    }
    fallback
}

fn date_from_filename(name: &str) -> Option<String> {
    let re = regex::Regex::new(r"(\d{4})[-_.](\d{2})[-_.](\d{2})").ok()?;
    let caps = re.captures(name)?;
    Some(format!("{}-{}-{}", &caps[1], &caps[2], &caps[3]))
}

fn learned_category(hints: &MemoryHints) -> Option<String> {
    if hints.examples.len() < 3 {
        return None;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for example in &hints.examples {
        *counts.entry(example.category.as_str()).or_default() += 1;
    }
    let (category, count) = counts.into_iter().max_by_key(|(_, n)| *n)?;
    if count >= 3 && (count as f32) / (hints.examples.len() as f32) >= 0.6 {
        Some(category.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;
    use crate::model::{FileKind, Metadata, Palette};

    fn request(kind: FileKind, name: &str, meta: Metadata) -> AnalyzeRequest {
        AnalyzeRequest {
            filename: name.to_string(),
            relative_path: name.to_string(),
            kind,
            size: 1000,
            metadata: meta,
            image: None,
            hints: MemoryHints::default(),
            settings: Settings::default(),
        }
    }

    #[test]
    fn screenshots_are_recognized() {
        let analysis = suggest(&request(
            FileKind::Image,
            "Screenshot 2024-03-12.png",
            Metadata::default(),
        ));
        assert_eq!(analysis.category, "Screenshots");
    }

    #[test]
    fn green_images_become_nature() {
        let meta = Metadata {
            palette: Some(Palette {
                r: 40,
                g: 120,
                b: 60,
                brightness: 0.4,
                saturation: 0.5,
                green_ratio: 0.7,
                blue_ratio: 0.1,
            }),
            ..Default::default()
        };
        let analysis = suggest(&request(FileKind::Image, "IMG_12.jpg", meta));
        assert_eq!(analysis.category, "Nature");
        assert_eq!(analysis.stem, "green_outdoor_scene");
    }

    #[test]
    fn audio_uses_tags() {
        let meta = Metadata {
            title: Some("Midnight Drive".into()),
            artist: Some("Neon Harbor".into()),
            album: Some("City Lights".into()),
            year: Some(2024),
            ..Default::default()
        };
        let analysis = suggest(&request(FileKind::Audio, "track01.mp3", meta));
        assert_eq!(analysis.category, "Music");
        assert_eq!(analysis.stem, "2024_Neon_Harbor_City_Lights_Midnight_Drive");
        assert!(analysis.confidence > 0.7);
    }

    #[test]
    fn invoices_are_finance() {
        let meta = Metadata {
            excerpt: Some("INVOICE 2024-03 Acme Design Studio Total due 1200 EUR".into()),
            word_count: Some(10),
            ..Default::default()
        };
        let analysis = suggest(&request(FileKind::Pdf, "download.pdf", meta));
        assert_eq!(analysis.category, "Finance");
        assert!(analysis
            .stem
            .starts_with("invoice_2024_03_acme_design_studio"));
    }
}
