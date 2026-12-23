use crate::{ProviderMeta, TranslateError, TranslateRequest, TranslationProvider};
use async_trait::async_trait;
use serde_json::Value;

pub struct GoogleHttpProvider {
    endpoints: Vec<(EndpointMode, String)>,
}

#[derive(Debug, Clone, Copy)]
enum EndpointMode {
    Batch,
    Single,
}

impl Default for GoogleHttpProvider {
    fn default() -> Self {
        Self {
            endpoints: vec![
                (
                    EndpointMode::Batch,
                    "https://translate.googleapis.com/translate_a/t?client=dict-chrome-ex".into(),
                ),
                (
                    EndpointMode::Batch,
                    "https://clients5.google.com/translate_a/t?client=dict-chrome-ex".into(),
                ),
                (
                    EndpointMode::Batch,
                    "https://translate.googleapis.com/translate_a/t?client=gtx".into(),
                ),
                (
                    EndpointMode::Single,
                    "https://translate.googleapis.com/translate_a/single?client=gtx&dt=t".into(),
                ),
            ],
        }
    }
}

impl GoogleHttpProvider {
    pub fn with_single_endpoint(base_url: String) -> Self {
        Self {
            endpoints: vec![(EndpointMode::Single, base_url)],
        }
    }

    pub fn with_batch_endpoint(base_url: String) -> Self {
        Self {
            endpoints: vec![(EndpointMode::Batch, base_url)],
        }
    }
}

fn extract_batch(val: &Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        return Some(s.to_string());
    }
    if let Some(arr) = val.as_array() {
        if arr.is_empty() {
            return None;
        }
        // `["translated"]` or `[["translated", "en"]]`
        if let Some(first) = arr.first() {
            if let Some(s) = first.as_str() {
                return Some(s.to_string());
            }
            if let Some(inner) = first.as_array() {
                if let Some(s) = inner.first().and_then(Value::as_str) {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

fn extract_single(val: &Value) -> Option<String> {
    let sentences = val.as_array()?.first()?.as_array()?;
    let mut out = String::new();
    for seg in sentences {
        if let Some(part) = seg.as_array().and_then(|a| a.first()).and_then(Value::as_str) {
            out.push_str(part);
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

#[async_trait]
impl TranslationProvider for GoogleHttpProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "google_api",
            display_name: "Google Translate (Free HTTP)",
            requires_api_key: false,
            has_model: false,
            has_api_url: false,
            has_ollama_host: false,
            key_hint_url: "",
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

        let sl = if req.from_iso.is_empty() {
            "auto"
        } else {
            &req.from_iso
        };
        let tl = if req.to_iso.is_empty() {
            "en"
        } else {
            &req.to_iso
        };

        let mut last_err = TranslateError::Http("No endpoints configured".into());

        for (mode, base) in &self.endpoints {
            let sep = if base.contains('?') { '&' } else { '?' };
            let url = format!(
                "{base}{sep}sl={}&tl={}",
                url::form_urlencoded::byte_serialize(sl.as_bytes()).collect::<String>(),
                url::form_urlencoded::byte_serialize(tl.as_bytes()).collect::<String>()
            );

            let resp = match client
                .post(&url)
                .header("Accept", "application/json")
                .form(&[("q", req.text.as_str())])
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_err = TranslateError::Http(e.to_string());
                    continue;
                }
            };

            let status = resp.status();
            if !status.is_success() {
                last_err = TranslateError::Api {
                    status: status.as_u16(),
                    detail: status.canonical_reason().unwrap_or("HTTP error").to_string(),
                };
                continue;
            }

            let val: Value = match resp.json().await {
                Ok(v) => v,
                Err(e) => {
                    last_err = TranslateError::UnexpectedResponse(e.to_string());
                    continue;
                }
            };

            let extracted = match mode {
                EndpointMode::Batch => extract_batch(&val).or_else(|| extract_single(&val)),
                EndpointMode::Single => extract_single(&val).or_else(|| extract_batch(&val)),
            };

            if let Some(text) = extracted {
                return Ok(text.trim().to_string());
            }
            last_err = TranslateError::UnexpectedResponse(val.to_string());
        }

        Err(last_err)
    }
}
