pub mod spell;
pub mod substitutions;

pub use spell::SpellCorrector;
pub use substitutions::apply_substitutions;

use st_core::{LanguageCodes, Settings, Task};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::warn;

/// Combines user substitutions + cached Hunspell (`spellbook`) dictionary correction.
pub struct Corrector {
    hunspell_dir: PathBuf,
    dicts: HashMap<String, Option<SpellCorrector>>,
}

impl Corrector {
    pub fn new(hunspell_dir: PathBuf) -> Self {
        Self {
            hunspell_dir,
            dicts: HashMap::new(),
        }
    }

    pub fn reset(&mut self, hunspell_dir: PathBuf) {
        if self.hunspell_dir != hunspell_dir {
            self.hunspell_dir = hunspell_dir;
            self.dicts.clear();
        }
    }

    pub fn correct_task(&mut self, mut task: Task, settings: &Settings) -> Task {
        if task.recognized.is_empty() {
            task.corrected.clear();
            return task;
        }

        let effective_lang = task.effective_source_language().to_string();
        let mut text = task.recognized.clone();

        if settings.use_user_substitutions && !settings.user_substitutions.is_empty() {
            text = apply_substitutions(&text, &effective_lang, &settings.user_substitutions);
        }

        if task.use_hunspell
            && !LanguageCodes::is_auto(&effective_lang)
            && !effective_lang.contains('+')
        {
            let entry = self.dicts.entry(effective_lang.clone()).or_insert_with(|| {
                match SpellCorrector::load(&effective_lang, &self.hunspell_dir) {
                    Ok(sc) => Some(sc),
                    Err(e) => {
                        warn!("Failed to load hunspell dict for {effective_lang}: {e}");
                        None
                    }
                }
            });
            if let Some(sc) = entry {
                text = sc.correct_text(&text);
            }
        }

        task.corrected = text;
        task
    }
}
