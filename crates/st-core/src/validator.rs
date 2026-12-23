use crate::{LanguageId, Settings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    NoSourceInstalled,
    NoSourceSet,
    NoTranslatorInstalled,
    NoTranslatorSet,
    NoTargetSet,
    MissingApiKey(String),
}

impl ValidationError {
    pub fn message(&self) -> String {
        match self {
            Self::NoSourceInstalled => "No OCR recognizers installed (download in Update tab)".to_string(),
            Self::NoSourceSet => "Recognition language not set".to_string(),
            Self::NoTranslatorInstalled => "No translators available".to_string(),
            Self::NoTranslatorSet => "No translators enabled (selected)".to_string(),
            Self::NoTargetSet => "Translation language not set".to_string(),
            Self::MissingApiKey(id) => format!("Translator '{id}' requires an API key"),
        }
    }
}

pub struct SettingsValidator;

impl SettingsValidator {
    pub fn check(
        settings: &Settings,
        installed_ocr_langs: &[LanguageId],
        available_translators: &[String],
        requires_key: impl Fn(&str) -> bool,
    ) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        if installed_ocr_langs.is_empty() {
            errors.push(ValidationError::NoSourceInstalled);
        }
        if settings.source_language.is_empty() {
            errors.push(ValidationError::NoSourceSet);
        }
        if settings.do_translation {
            if available_translators.is_empty() {
                errors.push(ValidationError::NoTranslatorInstalled);
            }
            if settings.translators.is_empty() {
                errors.push(ValidationError::NoTranslatorSet);
            }
            if settings.target_language.is_empty() {
                errors.push(ValidationError::NoTargetSet);
            }
            for id in &settings.translators {
                if requires_key(id) {
                    let has_key = settings
                        .provider_configs
                        .get(id)
                        .map(|c| !c.api_key.trim().is_empty())
                        .unwrap_or(false);
                    if !has_key {
                        errors.push(ValidationError::MissingApiKey(id.clone()));
                    }
                }
            }
        }
        errors
    }

    pub fn correct(
        settings: &mut Settings,
        installed_ocr_langs: &[LanguageId],
        available_translators: &[String],
    ) -> bool {
        let mut changed = false;
        if settings.source_language.is_empty() && !installed_ocr_langs.is_empty() {
            settings.source_language = installed_ocr_langs[0].clone();
            changed = true;
        }
        if settings.do_translation && settings.translators.is_empty() && !available_translators.is_empty() {
            settings.translators = vec![available_translators[0].clone()];
            changed = true;
        }
        changed
    }
}
