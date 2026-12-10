//! OpenAI-compatible chat completions.
//!
//! This one transport covers OpenAI, Mistral, llama.cpp's server, LM Studio,
//! vLLM, LocalAI and most other local servers.

use base64::Engine as _;
use reqwest::Client;
use serde_json::{json, Value};

use super::{
    friendly_status, join_url, parse_or_prose, prompt, AiSuggestion, AnalyzeRequest, ProviderError,
};
use crate::config::ProviderSettings;
use crate::model::{FileKind, ModelInfo};

fn base_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/v1")
    }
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

    let content: Value = if let Some(image) = &request.image {
        let b64 = base64::engine::general_purpose::STANDARD.encode(image);
        json!([
            {"type": "text", "text": user},
            {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{b64}")}}
        ])
    } else {
        json!(user)
    };

    let mut body = json!({
        "model": provider.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": content}
        ],
        "temperature": provider.temperature,
        "max_tokens": 600,
        "stream": false
    });
    if matches!(
        provider.kind,
        crate::config::ProviderKind::OpenAi | crate::config::ProviderKind::Mistral
    ) {
        body["response_format"] = json!({"type": "json_object"});
    }

    let url = join_url(&base_url(&provider.base_url), "chat/completions");
    let mut response = send(client, provider, &url, &body).await?;

    // Some local servers reject response_format; retry once without it.
    if !response.status().is_success() && response.status().as_u16() == 400 {
        let status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        if text.to_lowercase().contains("response_format") {
            body.as_object_mut().map(|o| o.remove("response_format"));
            response = send(client, provider, &url, &body).await?;
            return finish(response, request.image.is_some(), request.kind).await;
        }
        return Err(friendly_status(status, &text));
    }

    finish(response, request.image.is_some(), request.kind).await
}

async fn send(
    client: &Client,
    provider: &ProviderSettings,
    url: &str,
    body: &Value,
) -> Result<reqwest::Response, ProviderError> {
    let mut req = client.post(url).json(body);
    let key = provider.resolved_api_key();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }
    req.send().await.map_err(|e| map_reqwest(provider, e))
}

async fn finish(
    response: reqwest::Response,
    image_attached: bool,
    kind: FileKind,
) -> Result<AiSuggestion, ProviderError> {
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad response envelope: {e}")))?;
    let content = &json["choices"][0]["message"]["content"];
    let raw = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join(""),
        _ => {
            return Err(ProviderError::Parse(
                "response had no message content".to_string(),
            ))
        }
    };
    parse_or_prose(&raw, image_attached, kind)
}

pub async fn models(
    client: &Client,
    provider: &ProviderSettings,
) -> Result<Vec<ModelInfo>, ProviderError> {
    let url = join_url(&base_url(&provider.base_url), "models");
    let mut req = client.get(&url);
    let key = provider.resolved_api_key();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }
    let response = req.send().await.map_err(|e| map_reqwest(provider, e))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(friendly_status(status.as_u16(), &text));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| ProviderError::Parse(format!("bad model list: {e}")))?;
    let mut out = Vec::new();
    if let Some(items) = json["data"].as_array() {
        for item in items {
            if let Some(id) = item["id"].as_str() {
                out.push(ModelInfo {
                    id: id.to_string(),
                    label: id.to_string(),
                    vision: Some(looks_like_vision(id)),
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

pub fn looks_like_vision(model: &str) -> bool {
    let m = model.to_lowercase();
    [
        "llava",
        "vision",
        "vl",
        "pixtral",
        "gemma3",
        "moondream",
        "minicpm-v",
        "internvl",
        "qwen2.5-vl",
        "qwen2-vl",
        "llama3.2-vision",
    ]
    .iter()
    .any(|needle| m.contains(needle))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_bases() {
        assert_eq!(
            base_url("http://localhost:8080"),
            "http://localhost:8080/v1"
        );
        assert_eq!(
            base_url("https://api.openai.com/v1/"),
            "https://api.openai.com/v1"
        );
    }

    #[test]
    fn spots_vision_models() {
        assert!(looks_like_vision("qwen2.5-vl-7b"));
        assert!(looks_like_vision("llava:13b"));
        assert!(!looks_like_vision("mistral-small-latest"));
    }
}
