use crate::anthropic::AnthropicProvider;
use crate::deepl::DeepLProvider;
use crate::gemini::GeminiProvider;
use crate::google_http::GoogleHttpProvider;
use crate::openai_compat::OpenAiCompatProvider;
use crate::{ProviderMeta, TranslateError, TranslateRequest, TranslationProvider};
use st_core::{LanguageCodes, ProxyType, Settings, Task};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

pub struct TranslationService {
    providers: HashMap<&'static str, Arc<dyn TranslationProvider>>,
    ordered_ids: Vec<&'static str>,
}

impl Default for TranslationService {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslationService {
    pub fn new() -> Self {
        let mut list: Vec<Arc<dyn TranslationProvider>> = vec![
            Arc::new(GoogleHttpProvider::default()),
            Arc::new(DeepLProvider::default()),
            Arc::new(AnthropicProvider),
            Arc::new(GeminiProvider),
        ];
        for p in OpenAiCompatProvider::builtin_providers() {
            list.push(Arc::new(p));
        }

        let mut providers = HashMap::new();
        let mut ordered_ids = Vec::with_capacity(list.len());
        for p in list {
            let id = p.meta().id;
            ordered_ids.push(id);
            providers.insert(id, p);
        }
        Self {
            providers,
            ordered_ids,
        }
    }

    pub fn with_custom_providers(list: Vec<Arc<dyn TranslationProvider>>) -> Self {
        let mut providers = HashMap::new();
        let mut ordered_ids = Vec::with_capacity(list.len());
        for p in list {
            let id = p.meta().id;
            ordered_ids.push(id);
            providers.insert(id, p);
        }
        Self {
            providers,
            ordered_ids,
        }
    }

    pub fn provider_metas(&self) -> Vec<ProviderMeta> {
        self.ordered_ids
            .iter()
            .filter_map(|id| self.providers.get(id).map(|p| p.meta()))
            .collect()
    }

    pub fn provider_ids(&self) -> Vec<String> {
        self.ordered_ids.iter().map(|s| s.to_string()).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Arc<dyn TranslationProvider>> {
        self.providers.get(id)
    }

    pub fn build_client(settings: &Settings) -> Result<reqwest::Client, TranslateError> {
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(settings.translation_timeout_secs.max(3)))
            .user_agent("ScreenTranslator/5.0 (Rust)")
            .danger_accept_invalid_certs(settings.ignore_ssl_errors);

        match settings.proxy_type {
            ProxyType::Disabled => {
                builder = builder.no_proxy();
            }
            ProxyType::System => {}
            ProxyType::Http | ProxyType::Socks5 => {
                let scheme = if settings.proxy_type == ProxyType::Socks5 {
                    "socks5h"
                } else {
                    "http"
                };
                if !settings.proxy_host_name.trim().is_empty() {
                    let proxy_url = format!(
                        "{scheme}://{}:{}",
                        settings.proxy_host_name.trim(),
                        settings.proxy_port
                    );
                    let mut proxy = reqwest::Proxy::all(&proxy_url)
                        .map_err(|e| TranslateError::InvalidConfig("Proxy".into(), e.to_string()))?;
                    if !settings.proxy_user.is_empty() {
                        proxy = proxy.basic_auth(&settings.proxy_user, &settings.proxy_password);
                    }
                    builder = builder.proxy(proxy);
                }
            }
        }

        builder
            .build()
            .map_err(|e| TranslateError::Http(e.to_string()))
    }

    /// Tests a single provider connection with a short sample text.
    pub async fn test_provider(
        &self,
        provider_id: &str,
        settings: &Settings,
    ) -> Result<String, TranslateError> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| TranslateError::InvalidConfig(provider_id.into(), "Unknown provider".into()))?;
        let client = Self::build_client(settings)?;
        let config = settings
            .provider_configs
            .get(provider_id)
            .cloned()
            .unwrap_or_default();
        let req = TranslateRequest {
            text: "Hello world".to_string(),
            from_iso: "en".to_string(),
            to_iso: LanguageCodes::iso639_1(&settings.target_language),
            config,
        };
        provider.translate(&client, &req).await
    }

    /// Translates `task` trying each enabled translator in order until one succeeds.
    /// Skips translation cleanly if text is empty or already matches target language.
    pub async fn translate_task(&self, mut task: Task, settings: &Settings) -> Task {
        if task.corrected.trim().is_empty() {
            debug!("Corrected text is empty; skipping translation");
            return task;
        }

        if !settings.do_translation || task.target_language.is_empty() {
            return task;
        }

        let effective_src = task.effective_source_language().to_string();
        if LanguageCodes::is_same_language(&task.corrected, &effective_src, &task.target_language) {
            debug!("Source text already matches target language; skipping translation");
            task.translated.clear();
            return task;
        }

        let client = match Self::build_client(settings) {
            Ok(c) => c,
            Err(e) => {
                task.error = format!("HTTP client error: {e}");
                return task;
            }
        };

        let from_iso = LanguageCodes::iso639_1(&effective_src);
        let to_iso = LanguageCodes::iso639_1(&task.target_language);

        let translator_list = if task.translators.is_empty() {
            settings.translators.clone()
        } else {
            task.translators.clone()
        };

        if translator_list.is_empty() {
            task.error = "No translators enabled".to_string();
            return task;
        }

        for id in &translator_list {
            let Some(provider) = self.providers.get(id.as_str()) else {
                task.translator_errors
                    .push(format!("{id}: unknown provider"));
                continue;
            };
            let config = settings
                .provider_configs
                .get(id)
                .cloned()
                .unwrap_or_default();
            let req = TranslateRequest {
                text: task.corrected.clone(),
                from_iso: from_iso.clone(),
                to_iso: to_iso.clone(),
                config,
            };

            debug!("Trying translator '{id}' ({from_iso} -> {to_iso})");
            match provider.translate(&client, &req).await {
                Ok(translated) => {
                    task.translated = translated;
                    task.used_translator = id.clone();
                    return task;
                }
                Err(e) => {
                    warn!("Translator '{id}' failed: {e}");
                    task.translator_errors.push(format!("{id}: {e}"));
                }
            }
        }

        task.error = format!(
            "All translators failed:\n{}",
            task.translator_errors.join("\n")
        );
        task
    }
}

pub fn all_provider_metas() -> Vec<ProviderMeta> {
    TranslationService::new().provider_metas()
}

pub fn provider_requires_api_key(id: &str) -> bool {
    all_provider_metas()
        .into_iter()
        .find(|m| m.id == id)
        .map(|m| m.requires_api_key)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deepl::map_deepl_lang;
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn registers_all_13_api_providers() {
        let svc = TranslationService::new();
        assert_eq!(svc.provider_metas().len(), 13);
        assert!(!provider_requires_api_key("google_api"));
        assert!(!provider_requires_api_key("ollama_api"));
        assert!(provider_requires_api_key("gemini_api"));
        assert!(provider_requires_api_key("claude_api"));
        assert!(provider_requires_api_key("openai_api"));
    }

    #[test]
    fn deepl_language_mapping() {
        assert_eq!(map_deepl_lang("zh-CN", true), "ZH-HANS");
        assert_eq!(map_deepl_lang("zh-TW", true), "ZH-HANT");
        assert_eq!(map_deepl_lang("zh-CN", false), "ZH");
        assert_eq!(map_deepl_lang("en", true), "EN-US");
        assert_eq!(map_deepl_lang("pt", true), "PT-PT");
        assert_eq!(map_deepl_lang("no", false), "NB");
    }

    #[tokio::test]
    async fn google_http_single_and_batch() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/batch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!(["Xin chào"])))
            .mount(&server)
            .await;

        let provider = GoogleHttpProvider::with_batch_endpoint(format!("{}/batch", server.uri()));
        let client = reqwest::Client::new();
        let req = TranslateRequest {
            text: "Hello".into(),
            from_iso: "en".into(),
            to_iso: "vi".into(),
            config: Default::default(),
        };
        let out = provider.translate(&client, &req).await.unwrap();
        assert_eq!(out, "Xin chào");
    }

    #[tokio::test]
    async fn deepl_api_mock() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .and(header("authorization", "DeepL-Auth-Key test-key:fx"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"translations": [{"text": "Hallo Welt"}]})),
            )
            .mount(&server)
            .await;

        let provider = DeepLProvider::with_url(format!("{}/v2/translate", server.uri()));
        let client = reqwest::Client::new();
        let mut cfg = st_core::ProviderConfig::default();
        cfg.api_key = "test-key:fx".into();
        let req = TranslateRequest {
            text: "Hello world".into(),
            from_iso: "en".into(),
            to_iso: "de".into(),
            config: cfg,
        };
        let out = provider.translate(&client, &req).await.unwrap();
        assert_eq!(out, "Hallo Welt");
    }

    #[tokio::test]
    async fn claude_gemini_and_openai_compat_with_think_stripping_and_fallback() {
        let server = MockServer::start().await;

        // Claude fails with 401 -> fallback should hit Gemini!
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(
                ResponseTemplate::new(401)
                    .set_body_json(json!({"error": {"message": "invalid api key"}})),
            )
            .mount(&server)
            .await;

        // Gemini Interactions succeeds
        Mock::given(method("POST"))
            .and(path("/v1/interactions"))
            .and(header("x-goog-api-key", "gem-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "steps": [{
                    "type": "model_output",
                    "content": [{"type": "text", "text": "Xin chào thế giới"}]
                }]
            })))
            .mount(&server)
            .await;

        // DeepSeek returns <think> block that must be stripped
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{
                    "message": {
                        "content": "<think>translating...</think>\nXin chào DeepSeek"
                    }
                }]
            })))
            .mount(&server)
            .await;

        let svc = TranslationService::new();
        let mut settings = Settings::default();
        settings.target_language = "vie".into();
        settings.translators = vec!["claude_api".into(), "gemini_api".into()];

        settings.provider_configs.get_mut("claude_api").unwrap().api_key = "bad".into();
        settings.provider_configs.get_mut("claude_api").unwrap().api_url =
            format!("{}/v1/messages", server.uri());

        settings.provider_configs.get_mut("gemini_api").unwrap().api_key = "gem-key".into();
        settings.provider_configs.get_mut("gemini_api").unwrap().api_url =
            format!("{}/v1/interactions", server.uri());

        let mut task = Task::default();
        task.source_language = "eng".into();
        task.target_language = "vie".into();
        task.corrected = "Hello world".into();

        let done = svc.translate_task(task, &settings).await;
        assert!(done.is_valid(), "error: {}", done.error);
        assert_eq!(done.used_translator, "gemini_api");
        assert_eq!(done.translated, "Xin chào thế giới");
        assert_eq!(done.translator_errors.len(), 1);

        // Now verify DeepSeek <think> stripping
        settings.provider_configs.get_mut("deepseek_api").unwrap().api_key = "ds-key".into();
        settings.provider_configs.get_mut("deepseek_api").unwrap().api_url =
            format!("{}/v1/chat/completions", server.uri());
        let ds_out = svc.test_provider("deepseek_api", &settings).await.unwrap();
        assert_eq!(ds_out, "Xin chào DeepSeek");
    }
}
