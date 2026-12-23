pub mod anthropic;
pub mod deepl;
pub mod gemini;
pub mod google_http;
pub mod openai_compat;
pub mod service;

use async_trait::async_trait;
use st_core::ProviderConfig;
use std::sync::OnceLock;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TranslateError {
    #[error("Missing API key for {0}")]
    MissingApiKey(String),
    #[error("Invalid configuration for {0}: {1}")]
    InvalidConfig(String, String),
    #[error("HTTP request failed: {0}")]
    Http(String),
    #[error("API error ({status}): {detail}")]
    Api { status: u16, detail: String },
    #[error("Unexpected response format: {0}")]
    UnexpectedResponse(String),
}

#[derive(Debug, Clone)]
pub struct TranslateRequest {
    pub text: String,
    pub from_iso: String,
    pub to_iso: String,
    pub config: ProviderConfig,
}

#[derive(Debug, Clone, Copy)]
pub struct ProviderMeta {
    pub id: &'static str,
    pub display_name: &'static str,
    pub requires_api_key: bool,
    pub has_model: bool,
    pub has_api_url: bool,
    pub has_ollama_host: bool,
    pub key_hint_url: &'static str,
}

#[async_trait]
pub trait TranslationProvider: Send + Sync {
    fn meta(&self) -> ProviderMeta;

    async fn translate(
        &self,
        client: &reqwest::Client,
        req: &TranslateRequest,
    ) -> Result<String, TranslateError>;
}

pub fn translation_system_prompt(from_iso: &str, to_iso: &str, no_citations: bool) -> String {
    let source_clause = if from_iso.is_empty() || from_iso == "auto" {
        "automatically detecting the source language".to_string()
    } else {
        format!("from {from_iso}")
    };
    let citations = if no_citations { ", citations" } else { "" };
    format!(
        "You are a professional translator. Translate the provided text {source_clause} into {to_iso}. \
         Preserve original formatting, line breaks, and punctuation. Output ONLY the translated text \
         without explanations, greetings, quotes{citations}, or markdown code blocks."
    )
}

pub fn strip_thinking(text: &str) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?is)<think>.*?</think>").unwrap());
    re.replace_all(text, "").trim().to_string()
}

pub use service::{TranslationService, all_provider_metas, provider_requires_api_key};
