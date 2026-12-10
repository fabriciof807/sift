//! The single prompt contract every provider shares.

use crate::model::{FileKind, MemoryHints, Metadata};

pub const PROMPT_VERSION: &str = "sift-prompt-7";

pub fn system_prompt(categories: &[String]) -> String {
    format!(
        r#"You are the naming engine inside Sift, a private file organizer.

You receive the metadata of one file and, when available, its extracted text or the image itself.
Suggest a clear, specific filename and exactly one category.

Return ONLY a JSON object in this shape:
{{"title":"...","category":"...","description":"...","confidence":0.0,"tags":["..."]}}

Rules:
- title: 2-6 plain English words describing the actual content. No file extension. No camera codes such as IMG_2048 or DSC_0001. No dates unless the date is the point. Do not start with "File" or "Image".
- category: exactly one of: {categories}.
- description: one short sentence (max 25 words) about what you saw and why that category fits. Be concrete. If you are unsure, say what is missing.
- confidence: number from 0 to 1.
- tags: up to 5 short lowercase tags.
- Never invent people, places, brands or events. Describe only what is visible or written in the file.
- For music and video, trust the embedded tags over guesses. Never invent an artist or album.
- If the content is unreadable, name it honestly from the filename and metadata, and lower the confidence.
- English only. JSON only, no markdown fences, no reasoning or explanation.
- Keep it short: one description sentence, at most 5 tags.
- If you truly cannot emit JSON, write one plain sentence describing the file instead."#,
        categories = categories.join(", ")
    )
}

pub fn user_prompt(
    filename: &str,
    rel_path: &str,
    kind: FileKind,
    size: u64,
    meta: &Metadata,
    hints: &MemoryHints,
    image_attached: bool,
) -> String {
    let mut out = String::new();
    out.push_str("FILE\n");
    out.push_str(&format!("name: {filename}\n"));
    out.push_str(&format!("type: {}\n", kind.as_str()));
    out.push_str(&format!("size: {}\n", human_size(size)));
    if !rel_path.is_empty() && rel_path != filename {
        out.push_str(&format!("location: {rel_path}\n"));
    }
    if let Some(mime) = &meta.mime {
        out.push_str(&format!("mime: {mime}\n"));
    }
    if let (Some(w), Some(h)) = (meta.width, meta.height) {
        out.push_str(&format!("dimensions: {w}x{h}\n"));
    }
    if let Some(taken) = &meta.taken_at {
        out.push_str(&format!("taken: {taken}\n"));
    }
    if let Some(camera) = &meta.camera {
        out.push_str(&format!("camera: {camera}\n"));
    }
    if let Some(gps) = meta.gps {
        out.push_str(&format!("gps: {:.4}, {:.4}\n", gps.lat, gps.lon));
    }

    let tag_fields = [
        ("title", meta.title.as_deref()),
        ("artist", meta.artist.as_deref()),
        ("album", meta.album.as_deref()),
        ("genre", meta.genre.as_deref()),
    ];
    let mut written_tags = false;
    for (label, value) in tag_fields {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            if !written_tags {
                out.push_str("EMBEDDED TAGS\n");
                written_tags = true;
            }
            out.push_str(&format!("{label}: {}\n", clip(value, 120)));
        }
    }
    if written_tags {
        if let Some(year) = meta.year {
            out.push_str(&format!("year: {year}\n"));
        }
        if let Some(track) = meta.track {
            out.push_str(&format!("track: {track}\n"));
        }
    }
    if let Some(duration) = meta.duration_secs {
        out.push_str(&format!("duration: {}\n", human_duration(duration)));
    }
    if let Some(pages) = meta.page_count {
        out.push_str(&format!("pages: {pages}\n"));
    }
    if let Some(words) = meta.word_count {
        out.push_str(&format!("words: {words}\n"));
    }

    if image_attached {
        out.push_str("\nThe image itself is attached. Describe only what is actually visible.\n");
    }

    if let Some(excerpt) = meta.excerpt.as_deref().filter(|e| !e.trim().is_empty()) {
        out.push_str("\nCONTENT EXCERPT\n\"\"\"\n");
        out.push_str(&clip(excerpt, 3_500));
        out.push_str("\n\"\"\"\n");
    }

    if !hints.examples.is_empty() {
        out.push_str("\nUSER'S PAST CHOICES (learn the style and category habits; do not copy names blindly)\n");
        for example in hints.examples.iter().take(6) {
            out.push_str(&format!(
                "- {} -> {}/{}\n",
                clip(&example.original_name, 80),
                example.category,
                clip(&example.final_stem, 80)
            ));
        }
    }
    if !hints.category_counts.is_empty() {
        let counts: Vec<String> = hints
            .category_counts
            .iter()
            .take(6)
            .map(|c| format!("{} ({})", c.category, c.count))
            .collect();
        out.push_str(&format!("\nMOST USED CATEGORIES: {}\n", counts.join(", ")));
    }

    if kind == FileKind::Audio {
        out.push_str("\nThis is audio: the filename will be built from its tags by a separate template, so focus on the display title and the right category.\n");
    }
    out.push_str("\nReturn the JSON object now.");
    out
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn human_duration(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

fn clip(input: &str, max_chars: usize) -> String {
    let cleaned = input.replace('\u{0000}', "").replace("\r\n", "\n");
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    cleaned.chars().take(max_chars).collect::<String>() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_contains_metadata_and_excerpt() {
        let meta = Metadata {
            title: Some("Midnight Drive".into()),
            artist: Some("Neon Harbor".into()),
            year: Some(2024),
            excerpt: Some("Some readable text".into()),
            ..Default::default()
        };
        let prompt = user_prompt(
            "song.mp3",
            "song.mp3",
            FileKind::Audio,
            1024,
            &meta,
            &MemoryHints::default(),
            false,
        );
        assert!(prompt.contains("Neon Harbor"));
        assert!(prompt.contains("Some readable text"));
        assert!(prompt.contains("audio"));
        assert!(system_prompt(&["Music".into()]).contains("Music"));
    }
}
