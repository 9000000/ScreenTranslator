use encoding_rs::Encoding;
use spellbook::Dictionary;
use st_core::LanguageCodes;
use std::fs;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SpellError {
    #[error("Hunspell directory does not exist: {0}")]
    MissingDir(String),
    #[error("No .aff or .dic files found in: {0}")]
    MissingDictFiles(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to parse Hunspell dictionary: {0}")]
    Parse(String),
}

pub struct SpellCorrector {
    dict: Dictionary,
}

impl SpellCorrector {
    pub fn load(language_id: &str, hunspell_root: &Path) -> Result<Self, SpellError> {
        let iso = LanguageCodes::iso639_1(language_id);
        let dir = hunspell_root.join(&iso);
        Self::load_from_dir(&dir)
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, SpellError> {
        if !dir.is_dir() {
            return Err(SpellError::MissingDir(dir.display().to_string()));
        }

        let mut aff_path = None;
        let mut dic_paths = Vec::new();
        for entry in fs::read_dir(dir)?.flatten() {
            let p = entry.path();
            match p.extension().and_then(|e| e.to_str()) {
                Some("aff") if aff_path.is_none() => aff_path = Some(p),
                Some("dic") => dic_paths.push(p),
                _ => {}
            }
        }
        dic_paths.sort();

        let (Some(aff_p), Some(dic_p)) = (aff_path, dic_paths.first()) else {
            return Err(SpellError::MissingDictFiles(dir.display().to_string()));
        };

        let aff_bytes = fs::read(&aff_p)?;
        let encoding = detect_aff_encoding(&aff_bytes);
        let (aff_str, _, _) = encoding.decode(&aff_bytes);

        let dic_bytes = fs::read(dic_p)?;
        let (dic_str, _, _) = encoding.decode(&dic_bytes);

        let dict = Dictionary::new(&aff_str, &dic_str)
            .map_err(|e| SpellError::Parse(format!("{e:?}")))?;
        Ok(Self { dict })
    }

    pub fn from_strings(aff: &str, dic: &str) -> Result<Self, SpellError> {
        let dict = Dictionary::new(aff, dic).map_err(|e| SpellError::Parse(format!("{e:?}")))?;
        Ok(Self { dict })
    }

    /// Corrects spelling word-by-word while preserving punctuation and whitespace,
    /// mirroring `HunspellCorrector::correct()` in `src/correct/hunspellcorrector.cpp`.
    pub fn correct_text(&self, original: &str) -> String {
        let mut result = String::with_capacity(original.len());
        let mut word = String::new();
        let mut separator = String::new();

        for ch in original.chars() {
            if ch.is_ascii_punctuation() || ch.is_whitespace() || (!ch.is_alphanumeric() && !ch.is_alphabetic()) {
                if !word.is_empty() {
                    result.push_str(&self.correct_word(&word));
                    word.clear();
                }
                separator.push(ch);
                continue;
            }
            if !ch.is_alphabetic() && word.is_empty() {
                separator.push(ch);
                continue;
            }
            if !separator.is_empty() {
                result.push_str(&separator);
                separator.clear();
            }
            word.push(ch);
        }

        if !word.is_empty() {
            result.push_str(&self.correct_word(&word));
        }
        result.push_str(&separator);
        result
    }

    fn correct_word(&self, word: &str) -> String {
        if word.is_empty() || self.dict.check(word) {
            return word.to_string();
        }
        let mut suggestions = Vec::new();
        self.dict.suggest(word, &mut suggestions);
        let Some(first) = suggestions.first() else {
            return word.to_string();
        };

        let dist = levenshtein(word, first);
        let max_dist = ((word.chars().count() as f64) * 0.2).floor().max(1.0) as usize;
        if dist <= max_dist {
            first.clone()
        } else {
            word.to_string()
        }
    }
}

fn detect_aff_encoding(aff_bytes: &[u8]) -> &'static Encoding {
    // Scan first 4KB for `SET <encoding>` directive in Hunspell .aff
    let sample = &aff_bytes[..aff_bytes.len().min(4096)];
    let lossy = String::from_utf8_lossy(sample);
    for line in lossy.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("SET ") {
            let label = rest.trim().as_bytes();
            if let Some(enc) = Encoding::for_label(label) {
                return enc;
            }
        }
    }
    encoding_rs::UTF_8
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    if a == b {
        return 0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    if a_chars.is_empty() {
        return b_chars.len();
    }
    if b_chars.is_empty() {
        return a_chars.len();
    }

    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];

    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (curr[j] + 1)
                .min(prev[j + 1] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrects_close_typo_and_preserves_punctuation() {
        let aff = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\n";
        let dic = "3\nhello\nworld\ntranslator\n";
        let sc = SpellCorrector::from_strings(aff, dic).unwrap();

        assert_eq!(sc.correct_text("helo, wrld!"), "hello, world!");
        // Unrelated far word should NOT be mangled
        assert_eq!(sc.correct_text("zzzzz"), "zzzzz");
    }

    #[test]
    fn levenshtein_basic() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("bạn", "ban"), 1);
    }
}
