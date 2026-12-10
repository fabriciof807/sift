//! Ollama's native chat API.

use base64::Engine as _;
use reqwest::Client;
use serde_json::{json, Value};

use super::{
    friendly_status, join_url, parse_or_prose, prompt, AiSuggestion, AnalyzeRequest, ProviderError,
};
use crate::config::ProviderSettings;
use crate::model::ModelInfo;

fn base_url(base: &str) -> String {
    let mut trimmed = base.trim().trim_end_matches('/').to_string();
    for suffix in ["/api", "/v1"] {
        if trimmed.ends_with(suffix) {
            trimmed.truncate(trimmed.len() - suffix.len());
        }
    }
    trimmed
}

pub async fn suggest(
    client: &Client,
    provider: &ProviderSettings,
    request: &AnalyzeRequest,
    categories: &[String],
) -> Result<AiSuggestion, ProviderError> {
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

    let mut msg = json!({"role": "user", "content": user});
    if let Some(image) = &request.image {
        msg["images"] = json!([base64::engine::general_purpose::STANDARD.encode(image)]);
    }

    let body = json!({
        "model": provider.model,
        "messages": [
            {"role": "system", "content": system},
            msg
        ],
        "stream": false,
        "format": "json",
        "options": {
            "temperature": provider.temperature,
            "num_predict": 600,
            "num_ctx": 8192
        }
    });

    let url = join_url(&base_url(&provider.base_url), "api/chat");
    let response = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| map_reqwest(provider, e))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad Ollama envelope: {e}")))?;
    let content = json["message"]["content"]
        .as_str()
        .ok_or_else(|| ProviderError::Parse("Ollama returned no message content".into()))?;
    parse_or_prose(content, request.image.is_some(), request.kind)
}

pub async fn models(
    client: &Client,
    provider: &ProviderSettings,
) -> Result<Vec<ModelInfo>, ProviderError> {
    let url = join_url(&base_url(&provider.base_url), "api/tags");
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| map_reqwest(provider, e))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad Ollama model list: {e}")))?;
    let mut out = Vec::new();
    if let Some(items) = json["models"].as_array() {
        for item in items {
            if let Some(name) = item["name"].as_str() {
                let family = item["details"]["family"].as_str().unwrap_or("");
                out.push(ModelInfo {
                    id: name.to_string(),
                    label: if family.is_empty() {
                        name.to_string()
                    } else {
                        format!("{name}  ({family})")
                    },
                    vision: Some(super::openai::looks_like_vision(name)),
                });
            }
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
