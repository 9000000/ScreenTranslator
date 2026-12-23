use crate::{
    ProviderMeta, TranslateError, TranslateRequest, TranslationProvider, translation_system_prompt,
};
use async_trait::async_trait;
use serde_json::{Value, json};

pub const DEFAULT_GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1/interactions";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.5-flash-lite";

#[derive(Default)]
pub struct GeminiProvider;

fn extract_interaction_text(data: &Value) -> Option<String> {
    if let Some(steps) = data.get("steps").and_then(Value::as_array) {
        let mut parts = Vec::new();
        for step in steps {
            if step.get("type").and_then(Value::as_str) == Some("model_output") {
                if let Some(content) = step.get("content").and_then(Value::as_array) {
                    for item in content {
                        if item.get("type").and_then(Value::as_str) == Some("text") {
                            if let Some(t) = item.get("text").and_then(Value::as_str) {
                                parts.push(t);
                            }
                        }
                    }
                }
            }
        }
        let joined = parts.join("").trim().to_string();
        if !joined.is_empty() {
            return Some(joined);
        }
    }

    if let Some(outputs) = data.get("outputs").and_then(Value::as_array) {
        let mut parts = Vec::new();
        for out in outputs {
            if out.get("type").and_then(Value::as_str) == Some("text") {
                if let Some(t) = out.get("text").and_then(Value::as_str) {
                    parts.push(t);
                }
            }
        }
        let joined = parts.join("").trim().to_string();
        if !joined.is_empty() {
            return Some(joined);
        }
    }

    data.get("output_text")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[async_trait]
impl TranslationProvider for GeminiProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "gemini_api",
            display_name: "Google Gemini API",
            requires_api_key: true,
            has_model: true,
            has_api_url: true,
            has_ollama_host: false,
            key_hint_url: "https://aistudio.google.com/app/apikey",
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
            return Err(TranslateError::MissingApiKey("Google Gemini API".into()));
        }

        let url = if req.config.api_url.trim().is_empty() {
            DEFAULT_GEMINI_URL
        } else {
            req.config.api_url.trim()
        };
        let model = if req.config.model.trim().is_empty() {
            DEFAULT_GEMINI_MODEL
        } else {
            req.config.model.trim()
        };

        let system = translation_system_prompt(&req.from_iso, &req.to_iso, false);
        let body = json!({
            "model": model,
            "system_instruction": system,
            "input": req.text,
            "store": false,
            "generation_config": {
                "max_output_tokens": 4096
            }
        });

        let resp = client
            .post(url)
            .header("x-goog-api-key", key)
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
            let err_obj = val.as_array().and_then(|a| a.first()).unwrap_or(&val);
            let detail = err_obj
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("Gemini error"))
                .to_string();
            return Err(TranslateError::Api {
                status: status.as_u16(),
                detail,
            });
        }

        if let Some(errs) = val.get("errors").and_then(Value::as_array) {
            if !errs.is_empty() {
                let msg = errs
                    .iter()
                    .map(|e| {
                        e.get("message")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| e.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                return Err(TranslateError::Api {
                    status: status.as_u16(),
                    detail: msg,
                });
            }
        }

        extract_interaction_text(&val)
            .ok_or_else(|| TranslateError::UnexpectedResponse(val.to_string()))
    }
}
