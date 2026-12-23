use chrono::{DateTime, Utc};
use md5::{Digest, Md5};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentState {
    NotAvailable,
    NotInstalled,
    UpdateAvailable,
    Actual,
}

impl ComponentState {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotAvailable => "Not available",
            Self::NotInstalled => "Not installed",
            Self::UpdateAvailable => "Update available",
            Self::Actual => "Up to date",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpdateFile {
    pub urls: Vec<String>,
    pub raw_path: String,
    pub expanded_path: PathBuf,
    pub md5: String,
    pub version: String,
    pub version_date: Option<DateTime<Utc>>,
    pub size: u64,
    pub is_app_archive: bool,
    pub state: ComponentState,
}

#[derive(Debug, Clone)]
pub struct UpdateComponent {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub state: ComponentState,
    pub files: Vec<UpdateFile>,
}

#[derive(Debug, Clone)]
pub struct UpdateCategory {
    pub name: String,
    pub components: Vec<UpdateComponent>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateManifest {
    pub categories: Vec<UpdateCategory>,
}

impl UpdateManifest {
    /// Parses the existing `updates.json` format (version 1).
    /// Supports `recognizers`, `correction`, and `app` (skips legacy JS `translators`).
    pub fn parse(
        data: &[u8],
        expansions: &HashMap<String, PathBuf>,
        current_app_version: &str,
    ) -> Result<Self, String> {
        let root: Value =
            serde_json::from_slice(data).map_err(|e| format!("Invalid updates.json: {e}"))?;
        let obj = root
            .as_object()
            .ok_or_else(|| "Root of updates.json must be an object".to_string())?;

        if obj.get("version").and_then(Value::as_i64) != Some(1) {
            return Err("Missing or unsupported updates.json version (expected 1)".to_string());
        }

        let mut categories = Vec::new();
        for cat_name in ["recognizers", "correction", "app"] {
            let Some(cat_obj) = obj.get(cat_name).and_then(Value::as_object) else {
                continue;
            };
            let mut components = Vec::new();
            for (comp_name, comp_val) in cat_obj {
                let Some(comp_obj) = comp_val.as_object() else {
                    continue;
                };
                let comp_version = comp_obj
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();

                let mut files = Vec::new();
                let mut total_size = 0u64;
                if let Some(arr) = comp_obj.get("files").and_then(Value::as_array) {
                    for fval in arr {
                        let Some(fobj) = fval.as_object() else {
                            continue;
                        };
                        let raw_path = fobj
                            .get("path")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        if raw_path.is_empty() {
                            continue;
                        }
                        let expanded_path = expand_path(&raw_path, expansions);
                        let urls = parse_urls(fobj.get("url"));
                        let md5 = fobj
                            .get("md5")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let version_date = fobj
                            .get("date")
                            .and_then(Value::as_str)
                            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                            .map(|d| d.with_timezone(&Utc));
                        let size = fobj.get("size").and_then(Value::as_u64).unwrap_or(0);
                        total_size += size;

                        let is_app_archive = cat_name == "app"
                            && urls.iter().any(|u| u.to_ascii_lowercase().ends_with(".zip"));

                        let mut uf = UpdateFile {
                            urls,
                            raw_path,
                            expanded_path,
                            md5,
                            version: comp_version.clone(),
                            version_date,
                            size,
                            is_app_archive,
                            state: ComponentState::NotAvailable,
                        };
                        uf.state = evaluate_file_state(&uf, current_app_version);
                        files.push(uf);
                    }
                }

                let state = aggregate_state(&files);
                components.push(UpdateComponent {
                    name: comp_name.clone(),
                    version: comp_version,
                    size: total_size,
                    state,
                    files,
                });
            }
            components.sort_by(|a, b| a.name.cmp(&b.name));
            categories.push(UpdateCategory {
                name: cat_name.to_string(),
                components,
            });
        }

        Ok(Self { categories })
    }

    pub fn has_updates(&self) -> bool {
        self.categories.iter().any(|c| {
            c.components
                .iter()
                .any(|comp| comp.state == ComponentState::UpdateAvailable)
        })
    }

    pub fn refresh_states(&mut self, current_app_version: &str) {
        for cat in &mut self.categories {
            for comp in &mut cat.components {
                for f in &mut comp.files {
                    f.state = evaluate_file_state(f, current_app_version);
                }
                comp.state = aggregate_state(&comp.files);
            }
        }
    }
}

fn parse_urls(val: Option<&Value>) -> Vec<String> {
    match val {
        Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn expand_path(raw: &str, expansions: &HashMap<String, PathBuf>) -> PathBuf {
    let mut out = raw.to_string();
    for (token, target) in expansions {
        if out.contains(token) {
            out = out.replace(token, &target.to_string_lossy());
        }
    }
    PathBuf::from(out)
}

fn aggregate_state(files: &[UpdateFile]) -> ComponentState {
    if files.is_empty() {
        return ComponentState::NotAvailable;
    }
    if files.iter().any(|f| f.state == ComponentState::UpdateAvailable) {
        ComponentState::UpdateAvailable
    } else if files.iter().any(|f| f.state == ComponentState::NotInstalled) {
        ComponentState::NotInstalled
    } else if files.iter().all(|f| f.state == ComponentState::Actual) {
        ComponentState::Actual
    } else {
        ComponentState::NotAvailable
    }
}

fn evaluate_file_state(file: &UpdateFile, current_app_version: &str) -> ComponentState {
    if !file.expanded_path.exists() {
        return if file.urls.is_empty() {
            ComponentState::NotAvailable
        } else {
            ComponentState::NotInstalled
        };
    }

    if file.is_app_archive && !file.version.is_empty() {
        return if compare_semver(&file.version, current_app_version) > 0 {
            ComponentState::UpdateAvailable
        } else {
            ComponentState::Actual
        };
    }

    if !file.md5.is_empty() {
        if let Ok(local_md5) = compute_file_md5(&file.expanded_path) {
            return if local_md5.eq_ignore_ascii_case(&file.md5) {
                ComponentState::Actual
            } else {
                ComponentState::UpdateAvailable
            };
        }
    }

    if let Some(remote_date) = file.version_date {
        if let Ok(meta) = fs::metadata(&file.expanded_path) {
            if let Ok(modified) = meta.modified() {
                let local_dt: DateTime<Utc> = modified.into();
                if remote_date > local_dt {
                    return ComponentState::UpdateAvailable;
                }
            }
        }
    }

    ComponentState::Actual
}

fn compute_file_md5(path: &Path) -> std::io::Result<String> {
    let data = fs::read(path)?;
    let mut hasher = Md5::new();
    hasher.update(&data);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn compare_semver(a: &str, b: &str) -> i32 {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| p.trim().parse::<u64>().unwrap_or(0))
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    let max_len = va.len().max(vb.len());
    for i in 0..max_len {
        let x = *va.get(i).unwrap_or(&0);
        let y = *vb.get(i).unwrap_or(&0);
        if x > y {
            return 1;
        }
        if x < y {
            return -1;
        }
    }
    0
}
