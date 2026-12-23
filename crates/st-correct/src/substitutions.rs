use st_core::{LanguageCodes, Substitution};

const MAX_PASSES: usize = 256;

/// Applies user-defined text substitutions matching `Corrector::substituteUser`
/// in `src/correct/corrector.cpp` (longest source string first, supporting multi-lang `+` and `any`).
pub fn apply_substitutions(source: &str, language: &str, all_subs: &[Substitution]) -> String {
    if source.is_empty() || all_subs.is_empty() {
        return source.to_string();
    }

    let lang_parts: Vec<&str> = language
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let any_id = LanguageCodes::any_language_id();

    let mut applicable: Vec<&Substitution> = all_subs
        .iter()
        .filter(|s| {
            !s.source.is_empty()
                && s.source != s.target
                && (s.language == any_id
                    || s.language == language
                    || lang_parts.iter().any(|p| *p == s.language))
        })
        .collect();

    if applicable.is_empty() {
        return source.to_string();
    }

    // Longest match first (stable sort preserves original priority on ties)
    applicable.sort_by(|a, b| b.source.chars().count().cmp(&a.source.chars().count()));

    let mut result = source.to_string();
    for _ in 0..MAX_PASSES {
        let mut applied = false;
        for sub in &applicable {
            if result.contains(&sub.source) {
                // Guard against self-expanding infinite loops (e.g. "a" -> "aa")
                if sub.target.contains(&sub.source) {
                    result = result.replace(&sub.source, &sub.target);
                    return result;
                }
                result = result.replace(&sub.source, &sub.target);
                applied = true;
                break;
            }
        }
        if !applied {
            break;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_match_and_any_language() {
        let subs = vec![
            Substitution {
                language: "eng".into(),
                source: "r".into(),
                target: "x".into(),
            },
            Substitution {
                language: "eng".into(),
                source: "rn".into(),
                target: "m".into(),
            },
            Substitution {
                language: "any".into(),
                source: "|".into(),
                target: "I".into(),
            },
        ];
        assert_eq!(apply_substitutions("| am rn", "eng", &subs), "I am m");
    }

    #[test]
    fn handles_multi_language_plus() {
        let subs = vec![Substitution {
            language: "vie".into(),
            source: "0".into(),
            target: "o".into(),
        }];
        assert_eq!(apply_substitutions("ch0", "eng+vie", &subs), "cho");
    }
}
