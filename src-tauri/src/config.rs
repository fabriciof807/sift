//! Persisted preferences, data locations and provider presets.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::taxonomy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    #[default]
    Heuristic,
    Ollama,
    LlamaCpp,
    Mistral,
    OpenAi,
    Gemini,
}

impl ProviderKind {
    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Heuristic => "Heuristic (offline)",
            ProviderKind::Ollama => "Ollama",
            ProviderKind::LlamaCpp => "llama.cpp",
            ProviderKind::Mistral => "Mistral",
            ProviderKind::OpenAi => "OpenAI",
            ProviderKind::Gemini => "Google Gemini",
        }
    }

    pub fn is_cloud(self) -> bool {
        matches!(
            self,
            ProviderKind::Mistral | ProviderKind::OpenAi | ProviderKind::Gemini
        )
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::Heuristic => "",
            ProviderKind::Ollama => "http://127.0.0.1:11434",
            ProviderKind::LlamaCpp => "http://127.0.0.1:8080/v1",
            ProviderKind::Mistral => "https://api.mistral.ai/v1",
            ProviderKind::OpenAi => "https://api.openai.com/v1",
            ProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            ProviderKind::Heuristic => "",
            ProviderKind::Ollama => "llava:7b",
            ProviderKind::LlamaCpp => "local-model",
            ProviderKind::Mistral => "mistral-small-latest",
            ProviderKind::OpenAi => "gpt-4o-mini",
            ProviderKind::Gemini => "gemini-2.5-flash",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettings {
    pub kind: ProviderKind,
    pub base_url: String,
    pub model: String,
    /// Stored locally with 0600 permissions. Environment variables win when
    /// this is empty.
    #[serde(default)]
    pub api_key: String,
    pub vision: bool,
    pub concurrency: u32,
    pub timeout_secs: u64,
    pub temperature: f32,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            kind: ProviderKind::Heuristic,
            base_url: String::new(),
            model: String::new(),
            api_key: String::new(),
            vision: true,
            concurrency: 3,
            timeout_secs: 120,
            temperature: 0.2,
        }
    }
}

impl ProviderSettings {
    /// Fill in a preset when the user switches provider without typing an URL.
    pub fn normalized(mut self) -> Self {
        if self.base_url.trim().is_empty() {
            self.base_url = self.kind.default_base_url().to_string();
        }
        if self.model.trim().is_empty() {
            self.model = self.kind.default_model().to_string();
        }
        self.concurrency = self.concurrency.clamp(1, 8);
        self.timeout_secs = self.timeout_secs.clamp(15, 600);
        self.temperature = self.temperature.clamp(0.0, 1.5);
        self
    }

    pub fn endpoint_host(&self) -> Option<String> {
        Url::parse(self.base_url.trim())
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_lowercase()))
    }

    pub fn is_loopback(&self) -> bool {
        match self.endpoint_host() {
            Some(host) => {
                host == "localhost"
                    || host == "127.0.0.1"
                    || host == "::1"
                    || host == "[::1]"
                    || host.starts_with("127.")
            }
            None => false,
        }
    }

    pub fn validate(&self, offline_only: bool) -> Result<()> {
        if self.kind == ProviderKind::Heuristic {
            return Ok(());
        }
        let url = Url::parse(self.base_url.trim())
            .with_context(|| format!("Base URL is not valid: {}", self.base_url))?;
        if !matches!(url.scheme(), "http" | "https") {
            anyhow::bail!("Base URL must start with http:// or https://");
        }
        if self.model.trim().is_empty() {
            anyhow::bail!("Choose a model name first");
        }
        if offline_only && !self.is_loopback() {
            anyhow::bail!(
                "Strict offline mode is on, so Sift only talks to localhost. Point the provider at a local server, or turn off strict offline mode in Privacy."
            );
        }
        if self.kind.is_cloud() && url.scheme() != "https" {
            anyhow::bail!("Cloud providers must use https://");
        }
        Ok(())
    }

    /// Environment variables are the safest place for a key; the settings file
    /// is the fallback for desktop users who prefer the UI.
    pub fn resolved_api_key(&self) -> String {
        if !self.api_key.trim().is_empty() {
            return self.api_key.trim().to_string();
        }
        let var = match self.kind {
            ProviderKind::OpenAi => "OPENAI_API_KEY",
            ProviderKind::Gemini => "GEMINI_API_KEY",
            ProviderKind::Mistral => "MISTRAL_API_KEY",
            _ => "SIFT_API_KEY",
        };
        std::env::var(var).unwrap_or_default().trim().to_string()
    }

    pub fn needs_key(&self) -> bool {
        matches!(
            self.kind,
            ProviderKind::OpenAi | ProviderKind::Gemini | ProviderKind::Mistral
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NamingStyle {
    #[default]
    Snake,
    Kebab,
    Title,
    Lower,
}

impl NamingStyle {
    pub fn label(self) -> &'static str {
        match self {
            NamingStyle::Snake => "snake_case",
            NamingStyle::Kebab => "kebab-case",
            NamingStyle::Title => "Title Case",
            NamingStyle::Lower => "lowercase words",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamingSettings {
    pub style: NamingStyle,
    /// Move files into category folders under the dropped folder.
    pub organize: bool,
    /// Add a year subfolder when a reliable year exists.
    pub include_year: bool,
    pub audio_template: String,
    pub custom_categories: Vec<String>,
}

impl Default for NamingSettings {
    fn default() -> Self {
        Self {
            style: NamingStyle::Snake,
            organize: true,
            include_year: false,
            audio_template: "{year}_{artist}_{album}_{title}".to_string(),
            custom_categories: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySettings {
    /// Refuse to send anything to a non-loopback endpoint.
    pub offline_only: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self { offline_only: true }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub provider: ProviderSettings,
    pub naming: NamingSettings,
    pub privacy: PrivacySettings,
    /// Last successfully scanned folders, newest first.
    pub recent_folders: Vec<String>,
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.provider = self.provider.normalized();
        self.naming.custom_categories = self
            .naming
            .custom_categories
            .into_iter()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty() && c.len() <= 40)
            .take(30)
            .collect();
        if self.naming.audio_template.trim().is_empty() {
            self.naming.audio_template = NamingSettings::default().audio_template;
        }
        if self.naming.audio_template.len() > 160 {
            self.naming.audio_template = self.naming.audio_template.chars().take(160).collect();
        }
        self.recent_folders = self
            .recent_folders
            .into_iter()
            .filter(|p| !p.trim().is_empty())
            .take(8)
            .collect();
        self
    }

    pub fn prompt_categories(&self) -> Vec<String> {
        taxonomy::allowed_for_prompt(&self.naming.custom_categories)
    }
}

/// Root for settings, the memory database, journals and caches.
/// `SIFT_DATA_DIR` makes the app portable and testable.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SIFT_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Sift")
}

pub fn configure_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SIFT_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Sift")
}

pub fn settings_path() -> PathBuf {
    configure_dir().join("settings.json")
}

pub fn ensure_dirs() -> Result<()> {
    fs::create_dir_all(configure_dir()).context("creating config directory")?;
    fs::create_dir_all(data_dir().join("history")).context("creating history directory")?;
    Ok(())
}

pub fn load() -> Settings {
    let path = settings_path();
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str::<Settings>(&raw)
            .map(|s| s.sanitized())
            .unwrap_or_else(|err| {
                eprintln!("[sift] settings file unreadable ({err}); using defaults");
                Settings::default()
            }),
        Err(_) => Settings::default(),
    }
}

pub fn save(settings: &Settings) -> Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localhost_detection() {
        let mut p = ProviderSettings {
            kind: ProviderKind::Ollama,
            base_url: "http://127.0.0.1:11434".into(),
            ..Default::default()
        };
        assert!(p.is_loopback());
        p.base_url = "http://localhost:8080/v1".into();
        assert!(p.is_loopback());
        p.base_url = "https://api.openai.com/v1".into();
        assert!(!p.is_loopback());
    }

    #[test]
    fn offline_blocks_cloud_endpoint() {
        let p = ProviderSettings {
            kind: ProviderKind::OpenAi,
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            ..Default::default()
        };
        assert!(p.validate(true).is_err());
        assert!(p.validate(false).is_ok());
    }

    #[test]
    fn presets_fill_blanks() {
        let p = ProviderSettings {
            kind: ProviderKind::Ollama,
            ..Default::default()
        }
        .normalized();
        assert_eq!(p.base_url, "http://127.0.0.1:11434");
        assert_eq!(p.model, "llava:7b");
    }
}
