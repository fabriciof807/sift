//! Google Gemini's generateContent API.

use base64::Engine as _;
use reqwest::Client;
use serde_json::{json, Value};

use super::{join_url, parse_or_prose, prompt, AiSuggestion, AnalyzeRequest, ProviderError};
use crate::config::ProviderSettings;
use crate::model::ModelInfo;

fn model_id(model: &str) -> String {
    model.trim().trim_start_matches("models/").to_string()
}

fn base_url(base: &str) -> String {
    base.trim().trim_end_matches('/').to_string()
}

pub async fn suggest(
    client: &Client,
    provider: &ProviderSettings,
    request: &AnalyzeRequest,
    categories: &[String],
) -> Result<AiSuggestion, ProviderError> {
    let key = provider.resolved_api_key();
    if key.is_empty() {
        return Err(ProviderError::Config(
            "Add a Gemini API key, or set GEMINI_API_KEY in the environment.".into(),
        ));
    }
    let system = prompt::system_prompt(categories);
    let user = prompt::user_prompt(
        &request.filename,
        &request.relative_path,
        request.kind,
        request.size,
        &request.metadata,
        &request.hints,
        request.image.is_some(),
    );

    let mut parts = vec![json!({"text": user})];
    if let Some(image) = &request.image {
        parts.push(json!({
            "inline_data": {
                "mime_type": "image/jpeg",
                "data": base64::engine::general_purpose::STANDARD.encode(image)
            }
        }));
    }

    let body = json!({
        "systemInstruction": {"parts": [{"text": system}]},
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {
            "temperature": provider.temperature,
            "maxOutputTokens": 600,
            "responseMimeType": "application/json"
        }
    });

    let url = format!(
        "{}/models/{}:generateContent",
        base_url(&provider.base_url),
        model_id(&provider.model)
    );
    let response = client
        .post(&url)
        .query(&[("key", key)])
        .json(&body)
        .send()
        .await
        .map_err(|e| map_reqwest(provider, e))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(super::friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad Gemini envelope: {e}")))?;
    if let Some(reason) = json["promptFeedback"]["blockReason"].as_str() {
        return Err(ProviderError::Parse(format!(
            "blocked by Gemini safety filters: {reason}"
        )));
    }
    let content = json["candidates"][0]["content"]["parts"]
        .as_array()
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    if content.trim().is_empty() {
        return Err(ProviderError::Parse(
            "Gemini returned an empty answer".into(),
        ));
    }
    parse_or_prose(&content, request.image.is_some(), request.kind)
}

pub async fn models(
    client: &Client,
    provider: &ProviderSettings,
) -> Result<Vec<ModelInfo>, ProviderError> {
    let key = provider.resolved_api_key();
    if key.is_empty() {
        return Err(ProviderError::Config(
            "Add a Gemini API key to list models.".into(),
        ));
    }
    let url = join_url(&base_url(&provider.base_url), "models");
    let response = client
        .get(&url)
        .query(&[("key", key)])
        .send()
        .await
        .map_err(|e| map_reqwest(provider, e))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(super::friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad Gemini model list: {e}")))?;
    let mut out = Vec::new();
    if let Some(items) = json["models"].as_array() {
        for item in items {
            let Some(name) = item["name"].as_str() else {
                continue;
            };
            let methods = item["supportedGenerationMethods"]
                .as_array()
                .map(|m| m.iter().any(|v| v.as_str() == Some("generateContent")))
                .unwrap_or(false);
            if !methods {
                continue;
            }
            let short = name.trim_start_matches("models/");
            let display = item["displayName"].as_str().unwrap_or(short);
            out.push(ModelInfo {
                id: short.to_string(),
                label: display.to_string(),
                vision: Some(true),
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

fn map_reqwest(provider: &ProviderSettings, error: reqwest::Error) -> ProviderError {
    if error.is_timeout() {
        return ProviderError::Timeout;
    }
    ProviderError::Network {
        host: provider
            .endpoint_host()
            .unwrap_or_else(|| provider.base_url.clone()),
        detail: error.to_string(),
    }
}
