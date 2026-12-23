pub mod installer;
pub mod manifest;

pub use installer::{Installer, InstallerError};
pub use manifest::{ComponentState, UpdateCategory, UpdateComponent, UpdateFile, UpdateManifest};

use reqwest::Client;
use st_core::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::{debug, warn};

pub const DEFAULT_UPDATES_URL: &str =
    "https://raw.githubusercontent.com/9000000/ScreenTranslator/master/updates.json";

pub fn default_expansions(settings: &Settings) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    map.insert("$tessdata$".to_string(), settings.tessdata_path.clone());
    map.insert("$hunspell$".to_string(), settings.hunspell_path.clone());
    map.insert("$appdir$".to_string(), settings.app_dir.clone());
    map
}

pub async fn fetch_manifest(
    client: &Client,
    url: &str,
    expansions: &HashMap<String, PathBuf>,
    current_app_version: &str,
) -> Result<UpdateManifest, String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch updates manifest: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Manifest request failed with HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed to read manifest body: {e}"))?;
    UpdateManifest::parse(&bytes, expansions, current_app_version)
}

/// Downloads a file trying each mirror URL in order and invokes `on_progress(downloaded, total)`.
pub async fn download_with_fallback<F>(
    client: &Client,
    urls: &[String],
    mut on_progress: F,
) -> Result<Vec<u8>, String>
where
    F: FnMut(u64, u64),
{
    use std::io::Write;
    let mut last_err = "No download URLs available".to_string();

    for url in urls {
        debug!("Downloading update file from {url}");
        let resp = match client.get(url).send().await {
            Ok(r) => r,
            Err(e) => {
                warn!("Mirror {url} failed: {e}");
                last_err = e.to_string();
                continue;
            }
        };
        if !resp.status().is_success() {
            last_err = format!("HTTP {} from {url}", resp.status());
            warn!("{last_err}");
            continue;
        }
        let total = resp.content_length().unwrap_or(0);
        let mut buf = Vec::with_capacity(total as usize);
        let mut stream = resp;
        let mut downloaded = 0u64;
        let mut failed = false;

        loop {
            match stream.chunk().await {
                Ok(Some(chunk)) => {
                    let _ = buf.write_all(&chunk);
                    downloaded += chunk.len() as u64;
                    on_progress(downloaded, total);
                }
                Ok(None) => break,
                Err(e) => {
                    last_err = format!("Stream error from {url}: {e}");
                    warn!("{last_err}");
                    failed = true;
                    break;
                }
            }
        }
        if !failed {
            return Ok(buf);
        }
    }

    Err(last_err)
}
