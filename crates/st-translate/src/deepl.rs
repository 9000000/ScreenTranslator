use crate::{ProviderMeta, TranslateError, TranslateRequest, TranslationProvider};
use async_trait::async_trait;
use serde_json::{Value, json};

pub struct DeepLProvider {
    override_url: Option<String>,
}

impl Default for DeepLProvider {
    fn default() -> Self {
        Self { override_url: None }
    }
}

impl DeepLProvider {
    pub fn with_url(url: String) -> Self {
        Self {
            override_url: Some(url),
        }
    }
}

pub fn map_deepl_lang(lang: &str, is_target: bool) -> String {
    if lang.is_empty() || lang.eq_ignore_ascii_case("auto") {
        return String::new();
    }
    let code = lang.to_ascii_uppercase();
    match code.as_str() {
        "ZH-CN" | "ZH" => {
            if is_target { "ZH-HANS" } else { "ZH" }.to_string()
        }
        "ZH-TW" => {
            if is_target { "ZH-HANT" } else { "ZH" }.to_string()
        }
        "EN" if is_target => "EN-US".to_string(),
        "PT" if is_target => "PT-PT".to_string(),
        "NO" => "NB".to_string(),
        _ => code,
    }
}

#[async_trait]
impl TranslationProvider for DeepLProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "deepl_api",
            display_name: "DeepL API",
            requires_api_key: true,
            has_model: false,
            has_api_url: false,
            has_ollama_host: false,
            key_hint_url: "https://www.deepl.com/your-account/keys",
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
            return Err(TranslateError::MissingApiKey("DeepL API".into()));
        }

        let url = self.override_url.as_deref().unwrap_or_else(|| {
            if key.ends_with(":fx") {
                "https://api-free.deepl.com/v2/translate"
            } else {
                "https://api.deepl.com/v2/translate"
            }
        });

        let target_lang = map_deepl_lang(&req.to_iso, true);
        let source_lang = map_deepl_lang(&req.from_iso, false);

        let mut body = json!({
            "text": [req.text],
            "target_lang": target_lang,
        });
        if !source_lang.is_empty() {
            body["source_lang"] = Value::String(source_lang);
        }

        let resp = client
            .post(url)
            .header("Authorization", format!("DeepL-Auth-Key {key}"))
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
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("DeepL error"))
                .to_string();
            return Err(TranslateError::Api {
                status: status.as_u16(),
                detail,
            });
        }

        val.get("translations")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("text"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .ok_or_else(|| TranslateError::UnexpectedResponse(val.to_string()))
    }
}
