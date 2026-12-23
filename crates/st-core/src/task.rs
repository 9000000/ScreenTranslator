use crate::{LanguageId, Point};
use image::RgbaImage;
use std::sync::Arc;

pub type Generation = u64;

#[derive(Debug, Clone)]
pub struct Task {
    pub generation: Generation,
    pub capture_point: Point,
    pub captured: Option<Arc<RgbaImage>>,

    pub recognized: String,
    pub corrected: String,
    pub translated: String,

    pub use_hunspell: bool,

    pub source_language: LanguageId,
    pub detected_language: LanguageId,
    pub target_language: LanguageId,

    pub translators: Vec<String>,
    pub used_translator: String,

    pub error: String,
    pub translator_errors: Vec<String>,
}

impl Default for Task {
    fn default() -> Self {
        Self {
            generation: 0,
            capture_point: Point::default(),
            captured: None,
            recognized: String::new(),
            corrected: String::new(),
            translated: String::new(),
            use_hunspell: false,
            source_language: String::new(),
            detected_language: String::new(),
            target_language: String::new(),
            translators: Vec::new(),
            used_translator: String::new(),
            error: String::new(),
            translator_errors: Vec::new(),
        }
    }
}

impl Task {
    pub fn is_null(&self) -> bool {
        self.captured.is_none() && !self.source_language.is_empty()
    }

    pub fn is_valid(&self) -> bool {
        self.error.is_empty()
    }

    pub fn effective_source_language(&self) -> &str {
        if self.detected_language.is_empty() {
            &self.source_language
        } else {
            &self.detected_language
        }
    }
}

pub type TaskArc = Arc<Task>;
