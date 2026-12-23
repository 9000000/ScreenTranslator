use crate::{
    ProviderMeta, TranslateError, TranslateRequest, TranslationProvider, strip_thinking,
    translation_system_prompt,
};
use async_trait::async_trait;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy)]
pub enum MaxTokensField {
    MaxTokens,
    MaxCompletionTokens,
    None,
}

#[derive(Debug, Clone)]
pub struct OpenAiCompatSpec {
    pub meta: ProviderMeta,
    pub default_url: &'static str,
    pub default_model: &'static str,
    pub max_tokens_field: MaxTokensField,
    pub max_tokens_value: u32,
    pub temperature: Option<f32>,
    pub strip_think_tags: bool,
    pub no_citations_prompt: bool,
    pub use_api_key_header: bool, // Azure AI Foundry uses `api-key` or Bearer
    pub is_ollama: bool,
}

pub struct OpenAiCompatProvider {
    spec: OpenAiCompatSpec,
}

impl OpenAiCompatProvider {
    pub fn new(spec: OpenAiCompatSpec) -> Self {
        Self { spec }
    }

    pub fn builtin_providers() -> Vec<Self> {
        vec![
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "openai_api",
                    display_name: "OpenAI API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://platform.openai.com/settings/organization/api-keys",
                },
                default_url: "https://api.openai.com/v1/chat/completions",
                default_model: "gpt-6-luna",
                max_tokens_field: MaxTokensField::MaxCompletionTokens,
                max_tokens_value: 2000,
                temperature: None,
                strip_think_tags: false,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "deepseek_api",
                    display_name: "DeepSeek API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://platform.deepseek.com/api_keys",
                },
                default_url: "https://api.deepseek.com/v1/chat/completions",
                default_model: "deepseek-flash",
                max_tokens_field: MaxTokensField::MaxTokens,
                max_tokens_value: 2000,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "groq_api",
                    display_name: "Groq API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://console.groq.com/keys",
                },
                default_url: "https://api.groq.com/openai/v1/chat/completions",
                default_model: "llama-3.3-70b-versatile",
                max_tokens_field: MaxTokensField::MaxTokens,
                max_tokens_value: 2000,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "ollama_api",
                    display_name: "Ollama (Local LLM)",
                    requires_api_key: false,
                    has_model: true,
                    has_api_url: false,
                    has_ollama_host: true,
                    key_hint_url: "http://localhost:11434",
                },
                default_url: "http://localhost:11434/v1/chat/completions",
                default_model: "llama3.2",
                max_tokens_field: MaxTokensField::None,
                max_tokens_value: 0,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: true,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "openrouter_api",
                    display_name: "OpenRouter API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://openrouter.ai/settings/keys",
                },
                default_url: "https://openrouter.ai/api/v1/chat/completions",
                default_model: "google/gemini-3.5-flash-lite",
                max_tokens_field: MaxTokensField::MaxTokens,
                max_tokens_value: 2000,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "perplexity_api",
                    display_name: "Perplexity API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://www.perplexity.ai/account/api/keys",
                },
                default_url: "https://api.perplexity.ai/orchestrator/v1/chat/completions",
                default_model: "perplexity/glm-5.3",
                max_tokens_field: MaxTokensField::MaxTokens,
                max_tokens_value: 2000,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: true,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "togetherai_api",
                    display_name: "Together AI API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://api.together.ai/settings/api-keys",
                },
                default_url: "https://api.together.xyz/v1/chat/completions",
                default_model: "deepseek-ai/DeepSeek-V4.1-Flash",
                max_tokens_field: MaxTokensField::MaxTokens,
                max_tokens_value: 2000,
                temperature: Some(0.3),
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "xai_api",
                    display_name: "xAI (Grok) API",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://console.x.ai/",
                },
                default_url: "https://api.x.ai/v1/chat/completions",
                default_model: "grok-4.7",
                max_tokens_field: MaxTokensField::MaxCompletionTokens,
                max_tokens_value: 2000,
                temperature: None,
                strip_think_tags: false,
                no_citations_prompt: false,
                use_api_key_header: false,
                is_ollama: false,
            }),
            Self::new(OpenAiCompatSpec {
                meta: ProviderMeta {
                    id: "github_api",
                    display_name: "Azure AI Foundry (OpenAI-compat)",
                    requires_api_key: true,
                    has_model: true,
                    has_api_url: true,
                    has_ollama_host: false,
                    key_hint_url: "https://ai.azure.com/",
                },
                default_url: "https://YOUR_RESOURCE.services.ai.azure.com/models/chat/completions?api-version=2024-05-01-preview",
                default_model: "gpt-4o-mini",
                max_tokens_field: MaxTokensField::MaxCompletionTokens,
                max_tokens_value: 2000,
                temperature: None,
                strip_think_tags: true,
                no_citations_prompt: false,
                use_api_key_header: true,
                is_ollama: false,
            }),
        ]
    }
}

#[async_trait]
impl TranslationProvider for OpenAiCompatProvider {
    fn meta(&self) -> ProviderMeta {
        self.spec.meta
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
        if self.spec.meta.requires_api_key && key.is_empty() {
            return Err(TranslateError::MissingApiKey(
                self.spec.meta.display_name.to_string(),
            ));
        }

        let url = if self.spec.is_ollama {
            let host = if req.config.ollama_host.trim().is_empty() {
                "http://localhost:11434"
            } else {
                req.config.ollama_host.trim()
            };
            format!("{}/v1/chat/completions", host.trim_end_matches('/'))
        } else if req.config.api_url.trim().is_empty() {
            self.spec.default_url.to_string()
        } else {
            req.config.api_url.trim().to_string()
        };

        if url.contains("YOUR_RESOURCE") {
            return Err(TranslateError::InvalidConfig(
                self.spec.meta.display_name.to_string(),
                "Please configure your Azure AI Foundry endpoint URL".into(),
            ));
        }

        let model = if req.config.model.trim().is_empty() {
            self.spec.default_model
        } else {
            req.config.model.trim()
        };

        let system = translation_system_prompt(
            &req.from_iso,
            &req.to_iso,
            self.spec.no_citations_prompt,
        );

        let mut body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": req.text }
            ]
        });

        match self.spec.max_tokens_field {
            MaxTokensField::MaxTokens => {
                body["max_tokens"] = json!(self.spec.max_tokens_value);
            }
            MaxTokensField::MaxCompletionTokens => {
                body["max_completion_tokens"] = json!(self.spec.max_tokens_value);
            }
            MaxTokensField::None => {}
        }
        if let Some(temp) = self.spec.temperature {
            body["temperature"] = json!(temp);
        }

        let mut builder = client.post(&url).json(&body);
        if !key.is_empty() {
            if self.spec.use_api_key_header {
                builder = builder
                    .header("api-key", key)
                    .header("Authorization", format!("Bearer {key}"));
            } else {
                builder = builder.header("Authorization", format!("Bearer {key}"));
            }
        }
        if self.spec.meta.id == "openrouter_api" {
            builder = builder
                .header("HTTP-Referer", "https://github.com/9000000/ScreenTranslator")
                .header("X-Title", "ScreenTranslator");
        }

        let resp = builder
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
                .or_else(|| val.get("message").and_then(Value::as_str))
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("API error"))
                .to_string();
            return Err(TranslateError::Api {
                status: status.as_u16(),
                detail,
            });
        }

        let raw = val
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| TranslateError::UnexpectedResponse(val.to_string()))?;

        let cleaned = if self.spec.strip_think_tags {
            strip_thinking(raw)
        } else {
            raw.trim().to_string()
        };

        if cleaned.is_empty() {
            Err(TranslateError::UnexpectedResponse(val.to_string()))
        } else {
            Ok(cleaned)
        }
    }
}
