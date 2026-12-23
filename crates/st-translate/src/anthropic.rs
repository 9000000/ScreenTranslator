use crate::{
    ProviderMeta, TranslateError, TranslateRequest, TranslationProvider, translation_system_prompt,
};
use async_trait::async_trait;
use serde_json::{Value, json};

pub const DEFAULT_ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-haiku-5-5";
pub const ANTHROPIC_VERSION: &str = "2026-10-21";

#[derive(Default)]
pub struct AnthropicProvider;

#[async_trait]
impl TranslationProvider for AnthropicProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "claude_api",
            display_name: "Anthropic Claude API",
            requires_api_key: true,
            has_model: true,
            has_api_url: true,
            has_ollama_host: false,
            key_hint_url: "https://console.anthropic.com/settings/keys",
        }
    }

    async fn translate(
        &self,
        client: &reqwest::Client,
        req: &TranslateRequest,
    ) -> Result<String, TranslateError> {
        if req.text.trim().is_empty() {
            return Ok(String::new());
        }
        let key = req.config.api_key.trim();
        if key.is_empty() {
            return Err(TranslateError::MissingApiKey("Anthropic Claude API".into()));
        }

        let url = if req.config.api_url.trim().is_empty() {
            DEFAULT_ANTHROPIC_URL
        } else {
            req.config.api_url.trim()
        };
        let model = if req.config.model.trim().is_empty() {
            DEFAULT_ANTHROPIC_MODEL
        } else {
            req.config.model.trim()
        };

        let system = translation_system_prompt(&req.from_iso, &req.to_iso, false);
        let body = json!({
            "model": model,
            "max_tokens": 2000,
            "system": system,
            "messages": [
                { "role": "user", "content": req.text }
            ]
        });

        let resp = client
            .post(url)
            .header("x-api-key", key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .json(&body)
            .send()
            .await
            .map_err(|e| TranslateError::Http(e.to_string()))?;

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| TranslateError::UnexpectedResponse(e.to_string()))?;

        if !status.is_success() {
            let detail = val
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("Claude error"))
                .to_string();
            return Err(TranslateError::Api {
                status: status.as_u16(),
                detail,
            });
        }

        let mut parts = Vec::new();
        if let Some(arr) = val.get("content").and_then(Value::as_array) {
            for item in arr {
                if item.get("type").and_then(Value::as_str) == Some("text") {
                    if let Some(t) = item.get("text").and_then(Value::as_str) {
                        parts.push(t);
                    }
                }
            }
        }
        let joined = parts.join("").trim().to_string();
        if joined.is_empty() {
            Err(TranslateError::UnexpectedResponse(val.to_string()))
        } else {
            Ok(joined)
        }
    }
}
