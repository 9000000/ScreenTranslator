use crate::ffi::{self, OEM_DEFAULT, PSM_AUTO, TessBaseAPI, TesseractApi};
use crate::preprocess::{PreparedImage, prepare_image};
use image::RgbaImage;
use st_core::{LanguageCodes, LanguageId};
use std::ffi::{CStr, CString};
use std::fs;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("Failed to load Tesseract library: {0}")]
    LibraryLoad(String),
    #[error("Failed to initialize Tesseract for language '{0}' in '{1}'")]
    InitFailed(String, String),
    #[error("Failed to recognize text or no text selected")]
    EmptyResult,
    #[error("No recognition languages installed in '{0}'")]
    NoLanguagesInstalled(String),
    #[error("Invalid C string parameter: {0}")]
    InvalidString(String),
}

pub struct TesseractEngine {
    api: &'static TesseractApi,
    handle: *mut TessBaseAPI,
}

// Safety: Each TesseractEngine owns its TessBaseAPI handle exclusively and is only used
// from one thread at a time (moved to the OCR worker thread).
unsafe impl Send for TesseractEngine {}

impl TesseractEngine {
    pub fn new(language: &str, tessdata_path: &Path) -> Result<Self, OcrError> {
        let api = ffi::get_api().map_err(OcrError::LibraryLoad)?;
        let tess_lang = LanguageCodes::tesseract(language);
        let c_datapath = CString::new(tessdata_path.to_string_lossy().as_bytes())
            .map_err(|e| OcrError::InvalidString(e.to_string()))?;
        let c_lang = CString::new(tess_lang.as_bytes())
            .map_err(|e| OcrError::InvalidString(e.to_string()))?;

        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err(OcrError::InitFailed(
                language.to_string(),
                tessdata_path.display().to_string(),
            ));
        }

        let rc = unsafe { (api.init2)(handle, c_datapath.as_ptr(), c_lang.as_ptr(), OEM_DEFAULT) };
        if rc != 0 {
            unsafe { (api.delete)(handle) };
            return Err(OcrError::InitFailed(
                language.to_string(),
                tessdata_path.display().to_string(),
            ));
        }

        unsafe { (api.set_page_seg_mode)(handle, PSM_AUTO) };
        Ok(Self { api, handle })
    }

    pub fn recognize_prepared(&mut self, image: &PreparedImage) -> Result<(String, i32), OcrError> {
        let w = image.width() as i32;
        let h = image.height() as i32;
        if w <= 0 || h <= 0 {
            return Err(OcrError::EmptyResult);
        }

        unsafe {
            (self.api.set_image)(
                self.handle,
                image.as_raw().as_ptr(),
                w,
                h,
                1, // 1 byte per pixel (grayscale/binary)
                w, // bytes per line
            );
            let raw_text = (self.api.get_utf8_text)(self.handle);
            let conf = (self.api.mean_text_conf)(self.handle);
            (self.api.clear)(self.handle);

            let text = if raw_text.is_null() {
                String::new()
            } else {
                let s = CStr::from_ptr(raw_text)
                    .to_string_lossy()
                    .trim()
                    .to_string();
                (self.api.delete_text)(raw_text);
                s
            };

            if text.is_empty() {
                Err(OcrError::EmptyResult)
            } else {
                Ok((text, conf))
            }
        }
    }

    pub fn recognize_image(&mut self, image: &RgbaImage, dpi: f64) -> Result<(String, i32), OcrError> {
        let prepared = prepare_image(image, dpi);
        self.recognize_prepared(&prepared)
    }

    pub fn available_language_ids(tessdata_path: &Path) -> Vec<LanguageId> {
        let Ok(entries) = fs::read_dir(tessdata_path) else {
            return Vec::new();
        };
        let mut ids = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("traineddata") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if stem == "osd" || stem == "equ" {
                        continue;
                    }
                    ids.push(LanguageCodes::id_for_tesseract(stem));
                }
            }
        }
        ids.sort();
        ids.dedup();
        ids
    }
}

impl Drop for TesseractEngine {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.api.delete)(self.handle) };
            self.handle = std::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn loads_tesseract_5_runtime_and_inits_eng_if_available() {
        let Some(ver) = ffi::tesseract_version() else {
            // Skip gracefully on hosts without Tesseract shared library installed
            return;
        };
        assert!(
            ver.starts_with("5."),
            "Expected Tesseract 5.x runtime, got: {ver}"
        );

        let candidates = [
            PathBuf::from(r"C:\msys64\ucrt64\share\tessdata"),
            PathBuf::from("/usr/share/tesseract-ocr/5/tessdata"),
            PathBuf::from("/usr/share/tessdata"),
        ];
        if let Some(dir) = candidates.into_iter().find(|d| d.join("eng.traineddata").is_file()) {
            let langs = TesseractEngine::available_language_ids(&dir);
            assert!(langs.contains(&"eng".to_string()));
            let _engine = TesseractEngine::new("eng", &dir)
                .expect("Tesseract 5 should initialize eng.traineddata");
        }
    }
}
