use crate::LanguageId;
use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ResultMode {
    #[default]
    Widget,
    Tooltip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProxyType {
    Disabled,
    #[default]
    System,
    Socks5,
    Http,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substitution {
    pub language: LanguageId,
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProviderConfig {
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub api_url: String,
    #[serde(default)]
    pub ollama_host: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Hotkeys
    pub capture_hotkey: String,
    pub repeat_capture_hotkey: String,
    pub show_last_hotkey: String,
    pub clipboard_hotkey: String,
    pub capture_locked_hotkey: String,

    // General
    pub show_message_on_start: bool,
    pub run_at_system_start: bool,
    pub write_trace: bool,
    pub portable: bool,

    // Proxy
    pub proxy_type: ProxyType,
    pub proxy_host_name: String,
    pub proxy_port: u16,
    pub proxy_user: String,
    pub proxy_password: String,
    pub proxy_save_password: bool,

    // Updates
    pub auto_update_interval_days: u32,
    pub last_update_check: Option<DateTime<Utc>>,

    // Recognition
    pub source_language: LanguageId,

    // Correction
    pub use_hunspell: bool,
    pub use_user_substitutions: bool,
    pub user_substitutions: Vec<Substitution>,

    // Translation
    pub do_translation: bool,
    pub ignore_ssl_errors: bool,
    pub target_language: LanguageId,
    pub translation_timeout_secs: u64,
    pub translators: Vec<String>,
    pub provider_configs: BTreeMap<String, ProviderConfig>,

    // Representation
    pub result_show_type: ResultMode,
    pub font_family: String,
    pub font_size: u8,
    pub font_color: [u8; 3],
    pub background_color: [u8; 3],
    pub show_recognized: bool,
    pub show_captured: bool,

    // Derived runtime paths (not serialized)
    #[serde(skip)]
    pub tessdata_path: PathBuf,
    #[serde(skip)]
    pub hunspell_path: PathBuf,
    #[serde(skip)]
    pub app_dir: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        let mut s = Self {
            capture_hotkey: "Ctrl+Alt+Z".to_string(),
            repeat_capture_hotkey: "Ctrl+Alt+S".to_string(),
            show_last_hotkey: "Ctrl+Alt+X".to_string(),
            clipboard_hotkey: "Ctrl+Alt+C".to_string(),
            capture_locked_hotkey: "Ctrl+Alt+Q".to_string(),

            show_message_on_start: true,
            run_at_system_start: false,
            write_trace: false,
            portable: false,

            proxy_type: ProxyType::System,
            proxy_host_name: String::new(),
            proxy_port: 8080,
            proxy_user: String::new(),
            proxy_password: String::new(),
            proxy_save_password: false,

            auto_update_interval_days: 0,
            last_update_check: None,

            source_language: "auto".to_string(),

            use_hunspell: false,
            use_user_substitutions: true,
            user_substitutions: Vec::new(),

            do_translation: true,
            ignore_ssl_errors: false,
            target_language: "vie".to_string(),
            translation_timeout_secs: 15,
            translators: vec!["google_api".to_string()],
            provider_configs: default_provider_configs(),

            result_show_type: ResultMode::Widget,
            font_family: String::new(),
            font_size: 13,
            font_color: [0, 0, 0],
            background_color: [220, 220, 220],
            show_recognized: true,
            show_captured: true,

            tessdata_path: PathBuf::new(),
            hunspell_path: PathBuf::new(),
            app_dir: PathBuf::new(),
        };
        s.refresh_paths();
        s
    }
}

pub fn default_provider_configs() -> BTreeMap<String, ProviderConfig> {
    let mut map = BTreeMap::new();
    let entries = [
        ("google_api", "", "", ""),
        ("deepl_api", "", "", ""),
        ("claude_api", "claude-haiku-5-5", "https://api.anthropic.com/v1/messages", ""),
        ("gemini_api", "gemini-3.5-flash-lite", "https://generativelanguage.googleapis.com/v1/interactions", ""),
        ("openai_api", "gpt-6-luna", "https://api.openai.com/v1/chat/completions", ""),
        ("deepseek_api", "deepseek-flash", "https://api.deepseek.com/v1/chat/completions", ""),
        ("groq_api", "llama-3.3-70b-versatile", "https://api.groq.com/openai/v1/chat/completions", ""),
        ("openrouter_api", "google/gemini-3.5-flash-lite", "https://openrouter.ai/api/v1/chat/completions", ""),
        ("perplexity_api", "perplexity/glm-5.3", "https://api.perplexity.ai/orchestrator/v1/chat/completions", ""),
        ("togetherai_api", "deepseek-ai/DeepSeek-V4.1-Flash", "https://api.together.xyz/v1/chat/completions", ""),
        ("xai_api", "grok-4.7", "https://api.x.ai/v1/chat/completions", ""),
        ("github_api", "gpt-4o-mini", "https://YOUR_RESOURCE.services.ai.azure.com/models/chat/completions?api-version=2024-05-01-preview", ""),
        ("ollama_api", "llama3.2", "", "http://localhost:11434"),
    ];
    for (id, model, api_url, ollama_host) in entries {
        map.insert(
            id.to_string(),
            ProviderConfig {
                api_key: String::new(),
                model: model.to_string(),
                api_url: api_url.to_string(),
                ollama_host: ollama_host.to_string(),
            },
        );
    }
    map
}

impl Settings {
    pub fn exe_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn system_config_dir() -> PathBuf {
        ProjectDirs::from("com", "Gres", "ScreenTranslator")
            .map(|p| p.config_dir().to_path_buf())
            .unwrap_or_else(Self::exe_dir)
    }

    pub fn system_data_dir() -> PathBuf {
        ProjectDirs::from("com", "Gres", "ScreenTranslator")
            .map(|p| p.data_dir().to_path_buf())
            .unwrap_or_else(Self::exe_dir)
    }

    pub fn portable_config_path() -> PathBuf {
        Self::exe_dir().join("settings.toml")
    }

    pub fn config_path(&self) -> PathBuf {
        if self.portable {
            Self::portable_config_path()
        } else {
            Self::system_config_dir().join("settings.toml")
        }
    }

    pub fn refresh_paths(&mut self) {
        self.app_dir = Self::exe_dir();
        let base_assets = if self.portable {
            self.app_dir.join("assets")
        } else {
            Self::system_data_dir().join("assets")
        };
        self.tessdata_path = base_assets.join("tessdata");
        self.hunspell_path = base_assets.join("hunspell");

        // Ensure all known providers have an entry in provider_configs
        for (k, v) in default_provider_configs() {
            self.provider_configs.entry(k).or_insert(v);
        }
    }

    pub fn load() -> Self {
        let portable_path = Self::portable_config_path();
        if portable_path.exists() {
            let mut s = Self::load_from(&portable_path).unwrap_or_default();
            s.portable = true;
            s.refresh_paths();
            return s;
        }
        let sys_path = Self::system_config_dir().join("settings.toml");
        let mut s = Self::load_from(&sys_path).unwrap_or_default();
        s.portable = false;
        s.refresh_paths();
        s
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut s: Self = toml::from_str(&raw).map_err(|e| e.to_string())?;
        s.font_size = s.font_size.clamp(6, 24);
        s.refresh_paths();
        Ok(s)
    }

    pub fn save(&self) -> Result<(), String> {
        let path = self.config_path();
        if !self.portable {
            let portable_path = Self::portable_config_path();
            if portable_path.exists() {
                let _ = fs::remove_file(portable_path);
            }
        }
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut clone = self.clone();
        if !clone.proxy_save_password {
            clone.proxy_password.clear();
        }
        let toml_str = toml::to_string_pretty(&clone).map_err(|e| e.to_string())?;
        fs::write(path, toml_str).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn settings_roundtrip_toml() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("settings.toml");

        let mut s = Settings::default();
        s.target_language = "eng".to_string();
        s.font_size = 16;
        s.proxy_save_password = false;
        s.proxy_password = "secret".to_string();
        s.user_substitutions.push(Substitution {
            language: "eng".to_string(),
            source: "rn".to_string(),
            target: "m".to_string(),
        });

        s.save_to(&file).unwrap();
        let loaded = Settings::load_from(&file).unwrap();
        assert_eq!(loaded.target_language, "eng");
        assert_eq!(loaded.font_size, 16);
        assert!(loaded.proxy_password.is_empty());
        assert_eq!(loaded.user_substitutions.len(), 1);
        assert_eq!(loaded.provider_configs.len(), 13);
    }
}
