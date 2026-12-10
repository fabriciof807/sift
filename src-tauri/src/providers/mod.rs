//! Provider abstraction. Every backend returns the same `AiSuggestion`, so the
//! rest of the app never has to care where the intelligence came from.

pub mod gemini;
pub mod heuristic;
pub mod ollama;
pub mod openai;
pub mod prompt;

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::{ProviderKind, ProviderSettings, Settings};
use crate::model::{Analysis, FileKind, MemoryHints, Metadata};
use crate::naming;
use crate::taxonomy;

#[derive(Debug, Clone)]
pub struct AnalyzeRequest {
    pub filename: String,
    pub relative_path: String,
    pub kind: FileKind,
    pub size: u64,
    pub metadata: Metadata,
    /// JPEG bytes, only when the provider has vision enabled.
    pub image: Option<Vec<u8>>,
    pub hints: MemoryHints,
    pub settings: Settings,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AiSuggestion {
    #[serde(alias = "name", alias = "suggested_name", alias = "filename")]
    pub title: String,
    #[serde(alias = "folder", alias = "group")]
    pub category: String,
    #[serde(alias = "reason", alias = "why")]
    pub description: String,
    pub confidence: f32,
    pub tags: Vec<String>,
}

impl Default for AiSuggestion {
    fn default() -> Self {
        Self {
            title: String::new(),
            category: String::new(),
            description: String::new(),
            confidence: 0.5,
            tags: Vec::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("{0}")]
    Config(String),
    #[error("Could not reach {host}: {detail}. Is the model server running?")]
    Network { host: String, detail: String },
    #[error("The model server answered {code}: {message}")]
    Status { code: u16, message: String },
    #[error("The model did not return usable JSON ({0}). Try a model that follows instructions, or lower the temperature.")]
    Parse(String),
    #[error("The model took too long to answer")]
    Timeout,
    #[error("The model does not accept images")]
    VisionUnsupported,
}

pub struct Engine {
    pub settings: Settings,
    pub signature: String,
    pub http: reqwest::Client,
}

impl Engine {
    pub fn new(settings: Settings) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(settings.provider.timeout_secs))
            .connect_timeout(Duration::from_secs(8))
            .user_agent(concat!("Sift/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        let signature = provider_signature(&settings);
        Self {
            settings,
            signature,
            http: client,
        }
    }

    pub async fn suggest(&self, request: &AnalyzeRequest) -> Result<Analysis, ProviderError> {
        let provider = &self.settings.provider;
        if provider.kind == ProviderKind::Heuristic {
            return Ok(heuristic::suggest(request));
        }
        provider
            .validate(self.settings.privacy.offline_only)
            .map_err(|e| ProviderError::Config(e.to_string()))?;

        let categories = self.settings.prompt_categories();
        let mut warning = None;

        let outcome = match provider.kind {
            ProviderKind::Ollama => {
                ollama::suggest(&self.http, provider, request, &categories).await
            }
            ProviderKind::Gemini => {
                gemini::suggest(&self.http, provider, request, &categories).await
            }
            _ => openai::suggest(&self.http, provider, request, &categories).await,
        };

        let suggestion = match outcome {
            Ok(value) => value,
            Err(ProviderError::VisionUnsupported) if request.image.is_some() => {
                warning = Some(
                    "This model does not accept images; named from metadata instead.".to_string(),
                );
                let mut text_only = request.clone();
                text_only.image = None;
                match provider.kind {
                    ProviderKind::Ollama => {
                        ollama::suggest(&self.http, provider, &text_only, &categories).await
                    }
                    ProviderKind::Gemini => {
                        gemini::suggest(&self.http, provider, &text_only, &categories).await
                    }
                    _ => openai::suggest(&self.http, provider, &text_only, &categories).await,
                }?
            }
            Err(other) => return Err(other),
        };

        Ok(analysis_from_suggestion(
            request, suggestion, provider, warning,
        ))
    }
}

pub fn analysis_from_suggestion(
    request: &AnalyzeRequest,
    suggestion: AiSuggestion,
    provider: &ProviderSettings,
    warning: Option<String>,
) -> Analysis {
    let mut description = unwrap_nested_description(&suggestion.description);
    let mut title = suggestion.title.trim().trim_matches('"').to_string();
    let filename_stem = request
        .filename
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(&request.filename);
    let title_key = naming::slugify(&title, crate::config::NamingStyle::Snake);
    let file_key = naming::slugify(filename_stem, crate::config::NamingStyle::Snake);
    let ext_key = request
        .filename
        .rsplit_once('.')
        .map(|(_, ext)| naming::sanitize_ext(ext))
        .unwrap_or_default();
    // These repairs are for model answers only. The offline heuristic already
    // builds titles from content, and its descriptions are explanations, not
    // alternative names.
    if provider.kind != crate::config::ProviderKind::Heuristic {
        let generic = title.is_empty()
            || looks_like_camera_code(&title)
            || looks_like_noise_title(&title)
            || title_key == file_key
            || (!ext_key.is_empty() && title_key == format!("{file_key}_{ext_key}"));
        if generic {
            if let Some(from_description) = title_from_description(&description)
                .filter(|candidate| !looks_like_noise_title(candidate))
            {
                title = from_description;
            } else {
                title = naming::fallback_title(&request.filename, request.kind, &request.metadata);
            }
        } else if title_key.split('_').count() <= 2 {
            // "The sunset" is not a name; the description usually has a better one.
            if let Some(from_description) = title_from_description(&description) {
                if from_description.split_whitespace().count()
                    > title.split_whitespace().count() + 2
                {
                    title = from_description;
                }
            }
        }
    }
    let mut category = taxonomy::normalize_category(
        &suggestion.category,
        &request.settings.naming.custom_categories,
        request.kind,
    );
    let mut haystack = format!("{title}. {description}");
    if let Some(excerpt) = request.metadata.excerpt.as_deref() {
        haystack.push(' ');
        haystack.extend(excerpt.chars().take(1_500));
    }
    if let Some(genre) = request.metadata.genre.as_deref() {
        haystack.push(' ');
        haystack.push_str(genre);
    }
    // Models often answer the generic "Photos" even when their own description
    // clearly says forest, receipt, or screenshot. Trust the description.
    if category == taxonomy::default_category(request.kind) {
        let guessed = taxonomy::guess_from_text(request.kind, &haystack);
        if guessed != category {
            category = guessed.to_string();
        }
    }
    // A category that cannot apply to this kind (audio filed under Contracts,
    // a PDF under Photos) is always wrong. Re-derive it from the evidence.
    if !taxonomy::allowed_for_kind(request.kind, &category) {
        let guessed = taxonomy::guess_from_text(request.kind, &haystack);
        category = if guessed != taxonomy::default_category(request.kind) {
            guessed.to_string()
        } else {
            taxonomy::default_category(request.kind).to_string()
        };
    }
    let stem = naming::suggest_stem(
        request.kind,
        &title,
        &request.filename,
        &request.metadata,
        &request.settings.naming,
    );
    if description.trim().is_empty() {
        description = format!("Categorized as {category}.");
    } else {
        description = description.trim().chars().take(240).collect();
    }
    let confidence = suggestion.confidence.clamp(0.0, 1.0);
    let mut tags: Vec<String> = suggestion
        .tags
        .into_iter()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty() && t.len() <= 24)
        .take(6)
        .collect();
    tags.dedup();

    Analysis {
        title,
        stem,
        category,
        description,
        confidence,
        tags,
        engine: provider.kind.label().to_string(),
        model: if provider.kind == ProviderKind::Heuristic {
            "offline rules".to_string()
        } else {
            provider.model.clone()
        },
        needs_review: confidence < 0.55 || warning.is_some(),
        warning,
        cached: false,
    }
}

fn looks_like_camera_code(title: &str) -> bool {
    let lower = title.to_lowercase();
    if lower.starts_with("img_") || lower.starts_with("dsc_") || lower.starts_with("pxl_") {
        return true;
    }
    let compact: String = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    compact.chars().all(|c| c.is_ascii_digit())
}

/// Changes here must invalidate the analysis cache.
pub fn provider_signature(settings: &Settings) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(prompt::PROMPT_VERSION.as_bytes());
    hasher.update(settings.provider.kind.label().as_bytes());
    hasher.update(settings.provider.base_url.as_bytes());
    hasher.update(settings.provider.model.as_bytes());
    hasher.update(&[settings.provider.vision as u8]);
    hasher.update(format!("{:?}", settings.naming.style).as_bytes());
    hasher.update(settings.naming.audio_template.as_bytes());
    hasher.update(settings.naming.custom_categories.join("|").as_bytes());
    hasher.finalize().to_hex().to_string()[..16].to_string()
}

/// Downscale before sending: vision models do not need a 12 MP file, and the
/// upload stays predictable.
pub fn prepare_image(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 100 * 1024 * 1024 {
        return None;
    }
    let (width, height) = image::image_dimensions(path).ok()?;
    if width as u64 * height as u64 > 60_000_000 {
        return None;
    }
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let thumb = img.thumbnail(896, 896).to_rgb8();
    let mut buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 82);
    encoder.encode_image(&thumb).ok()?;
    Some(buf)
}

pub async fn list_models(
    provider: &ProviderSettings,
) -> Result<Vec<crate::model::ModelInfo>, ProviderError> {
    provider
        .validate(false)
        .map_err(|e| ProviderError::Config(e.to_string()))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .connect_timeout(Duration::from_secs(6))
        .user_agent(concat!("Sift/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| ProviderError::Network {
            host: "model server".into(),
            detail: e.to_string(),
        })?;
    match provider.kind {
        ProviderKind::Ollama => ollama::models(&client, provider).await,
        ProviderKind::Gemini => gemini::models(&client, provider).await,
        ProviderKind::Heuristic => Ok(Vec::new()),
        _ => openai::models(&client, provider).await,
    }
}

pub fn join_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim().trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

pub fn parse_suggestion(raw: &str) -> Result<AiSuggestion, ProviderError> {
    let text = raw.trim();
    let text = text
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if let Ok(value) = serde_json::from_str::<AiSuggestion>(text) {
        return Ok(value);
    }
    // Some models add a sentence before the object; take the outermost braces.
    let start = text
        .find('{')
        .ok_or_else(|| ProviderError::Parse(clip(raw)))?;
    let end = text
        .rfind('}')
        .ok_or_else(|| ProviderError::Parse(clip(raw)))?;
    if end <= start {
        return Err(ProviderError::Parse(clip(raw)));
    }
    serde_json::from_str::<AiSuggestion>(&text[start..=end])
        .map_err(|e| ProviderError::Parse(format!("{e}: {}", clip(raw))))
}

fn clip(input: &str) -> String {
    input.chars().take(280).collect()
}

/// Parse strict JSON, or — when an image was attached — keep a model's prose
/// description as a usable suggestion. Small vision models often ignore the
/// JSON instruction; their description is still the valuable part.
pub fn parse_or_prose(
    raw: &str,
    image_attached: bool,
    kind: FileKind,
) -> Result<AiSuggestion, ProviderError> {
    match parse_suggestion(raw) {
        Ok(value) => Ok(value),
        Err(strict_error) => {
            // Some servers return a JSON string containing JSON.
            let trimmed = raw.trim();
            if trimmed.starts_with('"') && trimmed.ends_with('"') {
                if let Ok(inner) = serde_json::from_str::<String>(trimmed) {
                    if let Ok(value) = parse_suggestion(&inner) {
                        return Ok(value);
                    }
                }
            }
            // Recover fields from malformed-but-recognizable JSON.
            if let Some(value) = recover_json_fields(raw, kind) {
                return Ok(value);
            }
            if image_attached || !raw.contains('{') {
                prose_suggestion(raw, kind).ok_or(strict_error)
            } else {
                Err(strict_error)
            }
        }
    }
}

fn recover_json_fields(raw: &str, kind: FileKind) -> Option<AiSuggestion> {
    let field = |name: &str| -> Option<String> {
        let pattern = format!(r#""{}"\s*:\s*"((?:\\.|[^"\\])*)""#, regex::escape(name));
        let captures = regex::Regex::new(&pattern).ok()?.captures(raw)?;
        let value = captures.get(1)?.as_str();
        serde_json::from_str::<String>(&format!("\"{value}\"")).ok()
    };
    let description = field("description")?;
    if description.trim().is_empty() {
        return None;
    }
    let title = field("title")
        .filter(|t| !t.trim().is_empty())
        .or_else(|| title_from_description(&description))
        .unwrap_or_else(|| "untitled".to_string());
    let category = field("category").unwrap_or_default();
    let confidence = regex::Regex::new(r#""confidence"\s*:\s*([0-9.]+)"#)
        .ok()
        .and_then(|re| re.captures(raw))
        .and_then(|caps| caps.get(1))
        .and_then(|value| value.as_str().parse::<f32>().ok())
        .unwrap_or(0.5);
    Some(AiSuggestion {
        title,
        category: if category.is_empty() {
            taxonomy::guess_from_text(kind, &description).to_string()
        } else {
            category
        },
        description: description.chars().take(240).collect(),
        confidence,
        tags: Vec::new(),
    })
}

/// Titles like "170 B" or "file" are metadata noise, not names.
fn looks_like_noise_title(title: &str) -> bool {
    let lower = title.trim().to_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return true;
    }
    matches!(
        lower.as_str(),
        "file" | "image" | "photo" | "picture" | "document" | "untitled" | "download"
    )
}

/// A small model may nest a whole JSON object inside the description field.
fn unwrap_nested_description(input: &str) -> String {
    let mut current = input.trim().to_string();
    for _ in 0..3 {
        let candidate = current.trim();
        let candidate = if candidate.starts_with('"') && candidate.ends_with('"') {
            serde_json::from_str::<String>(candidate).unwrap_or_else(|_| current.clone())
        } else {
            candidate.to_string()
        };
        if !candidate.trim_start().starts_with('{') {
            current = candidate;
            break;
        }
        let inner = match serde_json::from_str::<serde_json::Value>(candidate.trim()) {
            Ok(value) => value
                .get("description")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            Err(_) => scrape_description(&candidate),
        };
        let Some(inner) = inner else {
            current = candidate;
            break;
        };
        current = inner.trim().to_string();
    }
    current
}

/// Pull a description out of truncated or malformed JSON.
fn scrape_description(raw: &str) -> Option<String> {
    let (_, rest) = raw.split_once("\"description\"")?;
    let rest = rest.trim_start().trim_start_matches(':').trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => break,
            },
            '"' => break,
            other => out.push(other),
        }
    }
    let clean = out.trim();
    if clean.len() >= 4 {
        Some(clean.to_string())
    } else {
        None
    }
}

/// First useful clause of a free-form description, stripped of lead-ins.
pub fn title_from_description(text: &str) -> Option<String> {
    let mut text = text
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_string();
    if text.split_whitespace().count() < 2 {
        return None;
    }
    for lead in [
        "the image presents",
        "the image shows",
        "the image depicts",
        "this image shows",
        "this image depicts",
        "the photo shows",
        "the photo depicts",
        "in the image,",
        "this is a photo of",
        "this is an image of",
        "this is a picture of",
        "the picture shows",
        "it appears to be",
        "a photo of",
        "a picture of",
        "an image of",
        "photo of",
        "picture of",
    ] {
        if text.to_lowercase().starts_with(lead) {
            text = text[lead.len()..]
                .trim_start_matches([',', ':', ' '])
                .to_string();
            break;
        }
    }
    let clause = text
        .split(|c| ['.', ',', ';', ':', '!', '?', '\n'].contains(&c))
        .map(str::trim)
        .find(|part| part.split_whitespace().count() >= 2)
        .unwrap_or(text.as_str());
    let mut words: Vec<String> = clause
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect();
    while words.first().map(|word| {
        matches!(
            word.to_lowercase().as_str(),
            "a" | "an" | "the" | "this" | "that"
        )
    }) == Some(true)
    {
        words.remove(0);
    }
    while words.last().map(|word| {
        matches!(
            word.to_lowercase().as_str(),
            "with" | "against" | "in" | "on" | "of" | "and" | "at" | "by" | "from" | "to"
        )
    }) == Some(true)
    {
        words.pop();
    }
    // Cut descriptive tails at a preposition once the core phrase is intact:
    // "serene forest scene with tall trees" -> "serene forest scene".
    let cut = words.iter().enumerate().skip(3).find(|(_, word)| {
        matches!(
            word.to_lowercase().as_str(),
            "with"
                | "against"
                | "near"
                | "beside"
                | "surrounded"
                | "featuring"
                | "showing"
                | "under"
                | "above"
                | "behind"
                | "in"
                | "on"
                | "at"
                | "during"
                | "while"
                | "over"
                | "across"
                | "through"
                | "from"
        )
    });
    if let Some((index, _)) = cut {
        words.truncate(index);
    }
    words.truncate(7);
    if words.len() < 2 {
        return None;
    }
    Some(words.join(" "))
}

pub fn prose_suggestion(raw: &str, kind: FileKind) -> Option<AiSuggestion> {
    let text = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_string();
    if text.split_whitespace().count() < 3 {
        return None;
    }
    let lower = text.to_lowercase();
    if ["i cannot", "i can't", "unable to", "sorry,", "as an ai"]
        .iter()
        .any(|p| lower.starts_with(p))
    {
        return None;
    }
    let title = title_from_description(&text)?;
    let description: String = text.chars().take(240).collect();
    let category = taxonomy::guess_from_text(kind, &text).to_string();
    let mut tags: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let clean = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if clean.len() >= 5
            && !tags.contains(&clean)
            && !matches!(
                clean.as_str(),
                "image" | "there" | "which" | "their" | "about" | "against" | "depicts"
            )
        {
            tags.push(clean);
        }
        if tags.len() >= 5 {
            break;
        }
    }
    Some(AiSuggestion {
        title,
        category,
        description,
        confidence: 0.5,
        tags,
    })
}

pub fn friendly_status(code: u16, message: &str) -> ProviderError {
    let lower = message.to_lowercase();
    if lower.contains("image") || lower.contains("vision") || lower.contains("multimodal") {
        return ProviderError::VisionUnsupported;
    }
    if code == 401 || code == 403 {
        return ProviderError::Status {
            code,
            message: format!(
                "authentication failed — check the API key ({})",
                clip(message)
            ),
        };
    }
    if code == 404 {
        return ProviderError::Status {
            code,
            message: format!("endpoint or model not found ({})", clip(message)),
        };
    }
    ProviderError::Status {
        code,
        message: clip(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_inside_noise() {
        let raw = "Here you go:\n{\"title\":\"clouds over lake\",\"category\":\"Nature\",\"description\":\"Clouds over water.\",\"confidence\":0.9,\"tags\":[\"clouds\"]}\nThanks";
        let s = parse_suggestion(raw).unwrap();
        assert_eq!(s.title, "clouds over lake");
        assert_eq!(s.category, "Nature");
    }

    #[test]
    fn parses_fenced_json() {
        let raw = "```json\n{\"title\":\"x\",\"category\":\"Music\",\"confidence\":0.7}\n```";
        assert_eq!(parse_suggestion(raw).unwrap().category, "Music");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_suggestion("no json here").is_err());
    }

    #[test]
    fn camera_titles_are_replaced_with_descriptions() {
        let request = AnalyzeRequest {
            filename: "IMG_2049.jpg".into(),
            relative_path: "IMG_2049.jpg".into(),
            kind: FileKind::Image,
            size: 1000,
            metadata: crate::model::Metadata::default(),
            image: None,
            hints: MemoryHints::default(),
            settings: {
                let mut settings = Settings::default();
                settings.provider.kind = crate::config::ProviderKind::LlamaCpp;
                settings
            },
        };
        let suggestion = AiSuggestion {
            title: "IMG_2049.jpg".into(),
            category: "Photos".into(),
            description: "A serene forest scene with tall trees and a blue sky.".into(),
            confidence: 0.9,
            tags: vec![],
        };
        let analysis =
            analysis_from_suggestion(&request, suggestion, &request.settings.provider, None);
        assert_eq!(analysis.category, "Nature");
        assert_eq!(analysis.stem, "serene_forest_scene");
    }

    #[test]
    fn generic_titles_yield_to_descriptions() {
        let request = AnalyzeRequest {
            filename: "scan_0043.pdf".into(),
            relative_path: "scan_0043.pdf".into(),
            kind: FileKind::Pdf,
            size: 1000,
            metadata: crate::model::Metadata::default(),
            image: None,
            hints: MemoryHints::default(),
            settings: {
                let mut settings = Settings::default();
                settings.provider.kind = crate::config::ProviderKind::LlamaCpp;
                settings
            },
        };
        let suggestion = AiSuggestion {
            title: "Scan 0043.pdf".into(),
            category: "Finance".into(),
            description: "Invoice #2024-0312 from Acme Design Studio.".into(),
            confidence: 0.0,
            tags: vec![],
        };
        let analysis =
            analysis_from_suggestion(&request, suggestion, &request.settings.provider, None);
        assert!(
            analysis.stem.starts_with("invoice_2024_0312") || analysis.stem.starts_with("invoice")
        );
        assert_eq!(analysis.category, "Finance");
    }

    #[test]
    fn recovers_fields_from_malformed_json() {
        let raw = "Here: {\n \"title\": \"IMG_2049.jpg\", \"category\": \"Photos\", \"description\": \"A serene forest scene with tall trees.\", \"confidence\": 0.9 }";
        let suggestion = parse_or_prose(raw, true, FileKind::Image).unwrap();
        assert_eq!(suggestion.category, "Photos");
        assert!(suggestion.title.contains("IMG_2049"));
        assert!(suggestion.description.contains("forest"));
    }

    #[test]
    fn derives_titles_from_descriptions() {
        assert_eq!(
            title_from_description("A serene forest scene with tall trees and a blue sky."),
            Some("serene forest scene".into())
        );
    }

    #[test]
    fn keeps_vision_prose_as_a_suggestion() {
        let raw = "The image presents a serene mountain silhouette at sunset, with a large sun behind it.";
        let suggestion = parse_or_prose(raw, true, FileKind::Image).unwrap();
        assert_eq!(suggestion.category, "Nature");
        assert!(suggestion.title.to_lowercase().contains("mountain"));
        assert!(!suggestion.description.is_empty());
        assert!(parse_or_prose("not json", false, FileKind::Image).is_err());
        let doc = "This invoice from Acme Design Studio is due on March 30.";
        let suggestion = parse_or_prose(doc, false, FileKind::Pdf).unwrap();
        assert_eq!(suggestion.category, "Finance");
    }
}
