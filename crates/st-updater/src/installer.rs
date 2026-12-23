use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use thiserror::Error;
use zip::ZipArchive;

#[derive(Debug, Error)]
pub enum InstallerError {
    #[error("Path is outside allowed directories: {0}")]
    PathNotAllowed(String),
    #[error("Zip-slip path traversal detected in archive entry: {0}")]
    ZipSlip(String),
    #[error("Invalid zip archive: {0}")]
    InvalidZip(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct Installer {
    allowed_roots: Vec<PathBuf>,
}

impl Installer {
    pub fn new(allowed_roots: Vec<PathBuf>) -> Self {
        let normalized = allowed_roots
            .into_iter()
            .map(|p| normalize_lexical(&make_absolute(&p)))
            .collect();
        Self {
            allowed_roots: normalized,
        }
    }

    pub fn is_path_allowed(&self, path: &Path) -> bool {
        if self.allowed_roots.is_empty() {
            return true;
        }
        let target = normalize_lexical(&make_absolute(path));
        self.allowed_roots.iter().any(|root| path_starts_with(&target, root))
    }

    pub fn install_bytes(&self, dest: &Path, data: &[u8]) -> Result<(), InstallerError> {
        if !self.is_path_allowed(dest) {
            return Err(InstallerError::PathNotAllowed(dest.display().to_string()));
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }

        // If the downloaded payload is a .zip wrapping a single file (mirror `.zip` format),
        // extract its inner file when target itself does not end with `.zip`.
        if dest.extension().and_then(|e| e.to_str()) != Some("zip") && data.starts_with(b"PK\x03\x04") {
            let mut archive = ZipArchive::new(Cursor::new(data))
                .map_err(|e| InstallerError::InvalidZip(e.to_string()))?;
            if archive.len() == 1 {
                let mut entry = archive
                    .by_index(0)
                    .map_err(|e| InstallerError::InvalidZip(e.to_string()))?;
                let mut extracted = Vec::new();
                entry.read_to_end(&mut extracted)?;
                fs::write(dest, extracted)?;
                return Ok(());
            }
        }

        fs::write(dest, data)?;
        Ok(())
    }

    pub fn remove_file(&self, target: &Path) -> Result<(), InstallerError> {
        if !self.is_path_allowed(target) {
            return Err(InstallerError::PathNotAllowed(target.display().to_string()));
        }
        if target.exists() {
            fs::remove_file(target)?;
        }
        Ok(())
    }

    /// Extracts a ZIP archive into `dest_dir`, stripping a shared top-level directory prefix
    /// (matching `Installer::extractArchive` in C++) while rejecting zip-slip entries.
    pub fn extract_archive(&self, zip_data: &[u8], dest_dir: &Path) -> Result<(), InstallerError> {
        let mut archive = ZipArchive::new(Cursor::new(zip_data))
            .map_err(|e| InstallerError::InvalidZip(e.to_string()))?;

        // Detect common top-level directory prefix if all entries share one
        let mut common_prefix: Option<String> = None;
        let mut has_files = false;
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| InstallerError::InvalidZip(e.to_string()))?;
            let raw_name = entry.name().replace('\\', "/");
            if raw_name.contains("..") || raw_name.starts_with('/') {
                return Err(InstallerError::ZipSlip(raw_name));
            }
            if let Some((first, _rest)) = raw_name.split_once('/') {
                if !first.is_empty() {
                    has_files = true;
                    match &common_prefix {
                        None => common_prefix = Some(format!("{first}/")),
                        Some(p) if p == &format!("{first}/") => {}
                        Some(_) => {
                            common_prefix = Some(String::new());
                        }
                    }
                }
            } else {
                common_prefix = Some(String::new());
            }
        }
        let strip_prefix = if has_files {
            common_prefix.filter(|p| !p.is_empty())
        } else {
            None
        };

        fs::create_dir_all(dest_dir)?;
        let canon_dest = normalize_lexical(&make_absolute(dest_dir));

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| InstallerError::InvalidZip(e.to_string()))?;
            let raw_name = entry.name().replace('\\', "/");
            if raw_name.contains("..") || raw_name.starts_with('/') {
                return Err(InstallerError::ZipSlip(raw_name));
            }
            let rel = match &strip_prefix {
                Some(p) => raw_name.strip_prefix(p).unwrap_or(&raw_name),
                None => raw_name.as_str(),
            };
            if rel.is_empty() || rel.ends_with('/') {
                continue;
            }
            let out_path = normalize_lexical(&canon_dest.join(rel));
            if !path_starts_with(&out_path, &canon_dest) {
                return Err(InstallerError::ZipSlip(raw_name));
            }
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            fs::write(&out_path, buf)?;
        }

        Ok(())
    }
}

fn make_absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn path_starts_with(target: &Path, root: &Path) -> bool {
    let mut t_comps = target.components();
    for r_comp in root.components() {
        let Some(t_comp) = t_comps.next() else {
            return false;
        };
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            if !t_comp
                .as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&r_comp.as_os_str().to_string_lossy())
            {
                return false;
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            if t_comp != r_comp {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{ComponentState, UpdateManifest};
    use std::collections::HashMap;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            for (name, bytes) in entries {
                zw.start_file(*name, SimpleFileOptions::default()).unwrap();
                zw.write_all(bytes).unwrap();
            }
            zw.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn path_validation_blocks_traversal_and_prefix_confusion() {
        let dir = tempdir().unwrap();
        let allowed = dir.path().join("allowed_dir");
        let installer = Installer::new(vec![allowed.clone()]);

        assert!(installer.install_bytes(&allowed.join("ok.txt"), b"hi").is_ok());
        assert!(installer.install_bytes(&dir.path().join("unallowed/x.txt"), b"hi").is_err());
        assert!(installer.install_bytes(&allowed.join("../escape.txt"), b"hi").is_err());
        assert!(installer.install_bytes(&dir.path().join("allowed_dir_malicious/x.txt"), b"hi").is_err());
    }

    #[test]
    fn extract_archive_strips_prefix_and_blocks_zip_slip() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("out");
        let zip = make_zip(&[
            ("ScreenTranslator/screen-translator.exe", b"EXE_DATA"),
            ("ScreenTranslator/plugins/tls.dll", b"DLL_DATA"),
        ]);

        let installer = Installer::new(vec![]);
        installer.extract_archive(&zip, &dest).unwrap();
        assert_eq!(fs::read(dest.join("screen-translator.exe")).unwrap(), b"EXE_DATA");
        assert_eq!(fs::read(dest.join("plugins/tls.dll")).unwrap(), b"DLL_DATA");

        let bad_zip = make_zip(&[("../escaped.txt", b"MALICIOUS")]);
        assert!(installer.extract_archive(&bad_zip, &dest).is_err());
        assert!(!dir.path().join("escaped.txt").exists());
    }

    #[test]
    fn parses_real_repo_updates_json_and_app_version_check() {
        let dir = tempdir().unwrap();
        let fake_exe = dir.path().join("screen-translator.exe");
        fs::write(&fake_exe, b"dummy").unwrap();

        let json = br#"{
            "version": 1,
            "app": {
                "current": {
                    "version": "2.0.0",
                    "files": [{
                        "url": "https://example.com/ScreenTranslator-2.0.0-win64.zip",
                        "path": "$appdir$/screen-translator.exe",
                        "md5": "deadbeef"
                    }]
                }
            },
            "recognizers": {
                "English": {
                    "files": [{
                        "url": ["https://example.com/eng.traineddata"],
                        "path": "$tessdata$/eng.traineddata",
                        "date": "2020-03-09T08:28:45+01:00",
                        "size": 15400601
                    }]
                }
            }
        }"#;

        let mut exp = HashMap::new();
        exp.insert("$appdir$".into(), dir.path().to_path_buf());
        exp.insert("$tessdata$".into(), dir.path().join("tessdata"));

        let manifest = UpdateManifest::parse(json, &exp, "1.0.0").unwrap();
        assert!(manifest.has_updates());
        assert_eq!(manifest.categories.len(), 2);
        let rec = manifest.categories.iter().find(|c| c.name == "recognizers").unwrap();
        assert_eq!(rec.components[0].state, ComponentState::NotInstalled);
    }
}
