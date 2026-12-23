use crate::Size;
use unicode_script::{Script, UnicodeScript};

pub type LanguageId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageBundle {
    pub id: &'static str,
    pub iso639_1: &'static str,
    pub tesseract: &'static str,
    pub name: &'static str,
}

const CODES: &[LanguageBundle] = &[
    LanguageBundle { id: "afr", iso639_1: "af", tesseract: "afr", name: "Afrikaans" },
    LanguageBundle { id: "sqi", iso639_1: "sq", tesseract: "sqi", name: "Albanian" },
    LanguageBundle { id: "amh", iso639_1: "am", tesseract: "amh", name: "Amharic" },
    LanguageBundle { id: "ara", iso639_1: "ar", tesseract: "ara", name: "Arabic" },
    LanguageBundle { id: "hye", iso639_1: "hy", tesseract: "hye", name: "Armenian" },
    LanguageBundle { id: "asm", iso639_1: "as", tesseract: "asm", name: "Assamese" },
    LanguageBundle { id: "aze", iso639_1: "az", tesseract: "aze", name: "Azerbaijani" },
    LanguageBundle { id: "aze_cyrl", iso639_1: "az", tesseract: "aze_cyrl", name: "Azerbaijani (Cyrillic)" },
    LanguageBundle { id: "eus", iso639_1: "eu", tesseract: "eus", name: "Basque" },
    LanguageBundle { id: "bel", iso639_1: "be", tesseract: "bel", name: "Belarusian" },
    LanguageBundle { id: "ben", iso639_1: "bn", tesseract: "ben", name: "Bengali" },
    LanguageBundle { id: "bos", iso639_1: "bs", tesseract: "bos", name: "Bosnian" },
    LanguageBundle { id: "bre", iso639_1: "br", tesseract: "bre", name: "Breton" },
    LanguageBundle { id: "bul", iso639_1: "bg", tesseract: "bul", name: "Bulgarian" },
    LanguageBundle { id: "mya", iso639_1: "my", tesseract: "mya", name: "Burmese" },
    LanguageBundle { id: "cat", iso639_1: "ca", tesseract: "cat", name: "Catalan" },
    LanguageBundle { id: "ceb", iso639_1: "ceb", tesseract: "ceb", name: "Cebuano" },
    LanguageBundle { id: "chr", iso639_1: "chr", tesseract: "chr", name: "Cherokee" },
    LanguageBundle { id: "cos", iso639_1: "co", tesseract: "cos", name: "Corsican" },
    LanguageBundle { id: "hrv", iso639_1: "hr", tesseract: "hrv", name: "Croatian" },
    LanguageBundle { id: "ces", iso639_1: "cs", tesseract: "ces", name: "Czech" },
    LanguageBundle { id: "dan", iso639_1: "da", tesseract: "dan", name: "Danish" },
    LanguageBundle { id: "div", iso639_1: "dv", tesseract: "div", name: "Divehi, Dhivehi, Maldivian" },
    LanguageBundle { id: "nld", iso639_1: "nl", tesseract: "nld", name: "Dutch" },
    LanguageBundle { id: "dzo", iso639_1: "dz", tesseract: "dzo", name: "Dzongkha" },
    LanguageBundle { id: "eng", iso639_1: "en", tesseract: "eng", name: "English" },
    LanguageBundle { id: "enm", iso639_1: "en", tesseract: "enm", name: "English, Middle (1100-1500)" },
    LanguageBundle { id: "epo", iso639_1: "eo", tesseract: "epo", name: "Esperanto" },
    LanguageBundle { id: "est", iso639_1: "et", tesseract: "est", name: "Estonian" },
    LanguageBundle { id: "fao", iso639_1: "fo", tesseract: "fao", name: "Faroese" },
    LanguageBundle { id: "fil", iso639_1: "tl", tesseract: "fil", name: "Filipino" },
    LanguageBundle { id: "fin", iso639_1: "fi", tesseract: "fin", name: "Finnish" },
    LanguageBundle { id: "frk", iso639_1: "de", tesseract: "frk", name: "Frankish (Fraktur)" },
    LanguageBundle { id: "fra", iso639_1: "fr", tesseract: "fra", name: "French" },
    LanguageBundle { id: "frm", iso639_1: "fr", tesseract: "frm", name: "French, Middle (ca.1400-1600)" },
    LanguageBundle { id: "fry", iso639_1: "fy", tesseract: "fry", name: "Western Frisian" },
    LanguageBundle { id: "gla", iso639_1: "gd", tesseract: "gla", name: "Gaelic" },
    LanguageBundle { id: "gle", iso639_1: "ga", tesseract: "gle", name: "Irish" },
    LanguageBundle { id: "glg", iso639_1: "gl", tesseract: "glg", name: "Galician" },
    LanguageBundle { id: "kat", iso639_1: "ka", tesseract: "kat", name: "Georgian" },
    LanguageBundle { id: "kat_old", iso639_1: "ka", tesseract: "kat_old", name: "Georgian (Old)" },
    LanguageBundle { id: "deu", iso639_1: "de", tesseract: "deu", name: "German" },
    LanguageBundle { id: "ell", iso639_1: "el", tesseract: "ell", name: "Greek" },
    LanguageBundle { id: "grc", iso639_1: "el", tesseract: "grc", name: "Greek, Ancient (to 1453)" },
    LanguageBundle { id: "guj", iso639_1: "gu", tesseract: "guj", name: "Gujarati" },
    LanguageBundle { id: "hat", iso639_1: "ht", tesseract: "hat", name: "Haitian" },
    LanguageBundle { id: "hau", iso639_1: "ha", tesseract: "", name: "Hausa" },
    LanguageBundle { id: "heb", iso639_1: "he", tesseract: "heb", name: "Hebrew" },
    LanguageBundle { id: "hin", iso639_1: "hi", tesseract: "hin", name: "Hindi" },
    LanguageBundle { id: "hun", iso639_1: "hu", tesseract: "hun", name: "Hungarian" },
    LanguageBundle { id: "ibo", iso639_1: "ig", tesseract: "", name: "Igbo" },
    LanguageBundle { id: "iku", iso639_1: "iu", tesseract: "iku", name: "Inuktitut" },
    LanguageBundle { id: "ind", iso639_1: "id", tesseract: "ind", name: "Indonesian" },
    LanguageBundle { id: "isl", iso639_1: "is", tesseract: "isl", name: "Icelandic" },
    LanguageBundle { id: "ita", iso639_1: "it", tesseract: "ita", name: "Italian" },
    LanguageBundle { id: "ita_old", iso639_1: "it", tesseract: "ita_old", name: "Italian (Old)" },
    LanguageBundle { id: "jav", iso639_1: "jv", tesseract: "jav", name: "Javanese" },
    LanguageBundle { id: "jpn", iso639_1: "ja", tesseract: "jpn", name: "Japanese" },
    LanguageBundle { id: "jpn_vert", iso639_1: "ja", tesseract: "jpn_vert", name: "Japanese vertical" },
    LanguageBundle { id: "kan", iso639_1: "kn", tesseract: "kan", name: "Kannada" },
    LanguageBundle { id: "kaz", iso639_1: "kk", tesseract: "kaz", name: "Kazakh" },
    LanguageBundle { id: "khm", iso639_1: "km", tesseract: "khm", name: "Central Khmer" },
    LanguageBundle { id: "kir", iso639_1: "ky", tesseract: "kir", name: "Kyrgyz" },
    LanguageBundle { id: "kmr", iso639_1: "ku", tesseract: "kmr", name: "Kurdish (Kurmanji)" },
    LanguageBundle { id: "kor", iso639_1: "ko", tesseract: "kor", name: "Korean" },
    LanguageBundle { id: "kor_vert", iso639_1: "ko", tesseract: "kor_vert", name: "Korean vertical" },
    LanguageBundle { id: "kur", iso639_1: "ku", tesseract: "", name: "Kurdish" },
    LanguageBundle { id: "lao", iso639_1: "lo", tesseract: "lao", name: "Lao" },
    LanguageBundle { id: "lat", iso639_1: "la", tesseract: "lat", name: "Latin" },
    LanguageBundle { id: "lav", iso639_1: "lv", tesseract: "lav", name: "Latvian" },
    LanguageBundle { id: "lit", iso639_1: "lt", tesseract: "lit", name: "Lithuanian" },
    LanguageBundle { id: "ltz", iso639_1: "lb", tesseract: "ltz", name: "Luxembourgish" },
    LanguageBundle { id: "mal", iso639_1: "ml", tesseract: "mal", name: "Malayalam" },
    LanguageBundle { id: "mar", iso639_1: "mr", tesseract: "mar", name: "Marathi" },
    LanguageBundle { id: "mkd", iso639_1: "mk", tesseract: "mkd", name: "Macedonian" },
    LanguageBundle { id: "mlg", iso639_1: "mg", tesseract: "", name: "Malagasy" },
    LanguageBundle { id: "mlt", iso639_1: "mt", tesseract: "mlt", name: "Maltese" },
    LanguageBundle { id: "mon", iso639_1: "mn", tesseract: "mon", name: "Mongolian" },
    LanguageBundle { id: "mri", iso639_1: "mi", tesseract: "mri", name: "Maori" },
    LanguageBundle { id: "msa", iso639_1: "ms", tesseract: "msa", name: "Malay" },
    LanguageBundle { id: "nep", iso639_1: "ne", tesseract: "nep", name: "Nepali" },
    LanguageBundle { id: "nor", iso639_1: "no", tesseract: "nor", name: "Norwegian" },
    LanguageBundle { id: "oci", iso639_1: "oc", tesseract: "oci", name: "Occitan" },
    LanguageBundle { id: "ori", iso639_1: "or", tesseract: "ori", name: "Oriya" },
    LanguageBundle { id: "osd", iso639_1: "osd", tesseract: "osd", name: "Orientation & Script" },
    LanguageBundle { id: "pan", iso639_1: "pa", tesseract: "pan", name: "Punjabi" },
    LanguageBundle { id: "fas", iso639_1: "fa", tesseract: "fas", name: "Persian" },
    LanguageBundle { id: "pol", iso639_1: "pl", tesseract: "pol", name: "Polish" },
    LanguageBundle { id: "por", iso639_1: "pt", tesseract: "por", name: "Portuguese" },
    LanguageBundle { id: "pus", iso639_1: "ps", tesseract: "pus", name: "Pashto" },
    LanguageBundle { id: "que", iso639_1: "qu", tesseract: "que", name: "Quechua" },
    LanguageBundle { id: "ron", iso639_1: "ro", tesseract: "ron", name: "Romanian" },
    LanguageBundle { id: "rus", iso639_1: "ru", tesseract: "rus", name: "Russian" },
    LanguageBundle { id: "san", iso639_1: "sa", tesseract: "san", name: "Sanskrit" },
    LanguageBundle { id: "sin", iso639_1: "si", tesseract: "sin", name: "Sinhala, Sinhalese" },
    LanguageBundle { id: "slk", iso639_1: "sk", tesseract: "slk", name: "Slovak" },
    LanguageBundle { id: "slv", iso639_1: "sl", tesseract: "slv", name: "Slovenian" },
    LanguageBundle { id: "smo", iso639_1: "sm", tesseract: "", name: "Samoan" },
    LanguageBundle { id: "sna", iso639_1: "sn", tesseract: "", name: "Shona" },
    LanguageBundle { id: "snd", iso639_1: "sd", tesseract: "snd", name: "Sindhi" },
    LanguageBundle { id: "som", iso639_1: "so", tesseract: "", name: "Somali" },
    LanguageBundle { id: "spa", iso639_1: "es", tesseract: "spa", name: "Spanish" },
    LanguageBundle { id: "spa_old", iso639_1: "es", tesseract: "spa_old", name: "Spanish (Old)" },
    LanguageBundle { id: "srp", iso639_1: "sr", tesseract: "srp", name: "Serbian" },
    LanguageBundle { id: "srp_latn", iso639_1: "sr", tesseract: "srp_latn", name: "Serbian (Latin)" },
    LanguageBundle { id: "sun", iso639_1: "su", tesseract: "sun", name: "Sundanese" },
    LanguageBundle { id: "swa", iso639_1: "sw", tesseract: "swa", name: "Swahili" },
    LanguageBundle { id: "swe", iso639_1: "sv", tesseract: "swe", name: "Swedish" },
    LanguageBundle { id: "syr", iso639_1: "syr", tesseract: "syr", name: "Syriac" },
    LanguageBundle { id: "tam", iso639_1: "ta", tesseract: "tam", name: "Tamil" },
    LanguageBundle { id: "tat", iso639_1: "tt", tesseract: "tat", name: "Tatar" },
    LanguageBundle { id: "tel", iso639_1: "te", tesseract: "tel", name: "Telugu" },
    LanguageBundle { id: "tgk", iso639_1: "tg", tesseract: "tgk", name: "Tajik" },
    LanguageBundle { id: "tha", iso639_1: "th", tesseract: "tha", name: "Thai" },
    LanguageBundle { id: "tir", iso639_1: "ti", tesseract: "tir", name: "Tigrinya" },
    LanguageBundle { id: "bod", iso639_1: "bo", tesseract: "bod", name: "Tibetan" },
    LanguageBundle { id: "tgl", iso639_1: "tl", tesseract: "", name: "Tagalog" },
    LanguageBundle { id: "ton", iso639_1: "to", tesseract: "ton", name: "Tonga (Tonga Islands)" },
    LanguageBundle { id: "tur", iso639_1: "tr", tesseract: "tur", name: "Turkish" },
    LanguageBundle { id: "uig", iso639_1: "ug", tesseract: "uig", name: "Uighur, Uyghur" },
    LanguageBundle { id: "ukr", iso639_1: "uk", tesseract: "ukr", name: "Ukrainian" },
    LanguageBundle { id: "urd", iso639_1: "ur", tesseract: "urd", name: "Urdu" },
    LanguageBundle { id: "uzb", iso639_1: "uz", tesseract: "uzb", name: "Uzbek" },
    LanguageBundle { id: "uzb_cyrl", iso639_1: "uz", tesseract: "uzb_cyrl", name: "Uzbek (Cyrillic)" },
    LanguageBundle { id: "vie", iso639_1: "vi", tesseract: "vie", name: "Vietnamese" },
    LanguageBundle { id: "cym", iso639_1: "cy", tesseract: "cym", name: "Welsh" },
    LanguageBundle { id: "yid", iso639_1: "yi", tesseract: "yid", name: "Yiddish" },
    LanguageBundle { id: "yor", iso639_1: "yo", tesseract: "yor", name: "Yoruba" },
    LanguageBundle { id: "zul", iso639_1: "zu", tesseract: "", name: "Zulu" },
    // Custom entries
    LanguageBundle { id: "chi_sim", iso639_1: "zh-CN", tesseract: "chi_sim", name: "Chinese (Simplified)" },
    LanguageBundle { id: "chi_sim_vert", iso639_1: "zh-CN", tesseract: "chi_sim_vert", name: "Chinese (Simplified) vertical" },
    LanguageBundle { id: "chi_tra", iso639_1: "zh-TW", tesseract: "chi_tra", name: "Chinese (Traditional)" },
    LanguageBundle { id: "chi_tra_vert", iso639_1: "zh-TW", tesseract: "chi_tra_vert", name: "Chinese (Traditional) vertical" },
    LanguageBundle { id: "any", iso639_1: "auto", tesseract: "", name: "Any" },
    LanguageBundle { id: "auto", iso639_1: "auto", tesseract: "", name: "Auto" },
];

const VIETNAMESE_CHARS: &str =
    "àáảãạăắằẳẵặâấầẩẫậèéẻẽẹêếềểễệìíỉĩịòóỏõọôốồổỗộơớờởỡợùúủũụưứừửữựỳýỷỹỵ\
     ÀÁẢÃẠĂẮẰẲẴẶÂẤẦẨẪẬÈÉẺẼẸÊẾỀỂỄỆÌÍỈĨỊÒÓỎÕỌÔỐỒỔỖỘƠỚỜỞỠỢÙÚỦŨỤƯỨỪỬỮỰỲÝỶỸỴđĐ";

const VIETNAMESE_UNIQUE_CHARS: &str =
    "ảạăắằẳẵặấầẩẫậẻẽẹếềểễệỉĩịỏọốồổỗộơớờởỡợủũụưứừửữựỳỷỹỵ\
     ẢẠĂẮẰẲẴẶẤẦẨẪẬẺẼẸẾỀỂỄỆỈĨỊỎỌỐỒỔỖỘƠỚỜỞỠỢỦŨỤƯỨỪỬỮỰỲỶỸỴđĐ";

pub struct LanguageCodes;

impl LanguageCodes {
    pub fn all() -> &'static [LanguageBundle] {
        CODES
    }

    pub fn all_ids() -> Vec<LanguageId> {
        CODES.iter().map(|b| b.id.to_string()).collect()
    }

    pub fn target_language_ids() -> Vec<LanguageId> {
        let mut ids: Vec<&LanguageBundle> = CODES
            .iter()
            .filter(|b| !Self::is_auto(b.id) && !b.iso639_1.is_empty() && b.iso639_1 != "auto" && b.iso639_1 != "osd")
            .collect();
        ids.sort_by(|a, b| a.name.cmp(b.name));
        ids.into_iter().map(|b| b.id.to_string()).collect()
    }

    pub fn any_language_id() -> &'static str {
        "any"
    }

    pub fn auto_language_id() -> &'static str {
        "auto"
    }

    pub fn is_auto(id: &str) -> bool {
        id == "auto" || id == "any"
    }

    pub fn find(id: &str) -> Option<&'static LanguageBundle> {
        CODES.iter().find(|b| b.id == id)
    }

    pub fn id_for_name(name: &str) -> LanguageId {
        if name.contains('+') {
            return name
                .split('+')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .map(Self::id_for_name)
                .collect::<Vec<_>>()
                .join("+");
        }
        CODES
            .iter()
            .find(|b| b.name == name)
            .map(|b| b.id.to_string())
            .unwrap_or_else(|| name.to_string())
    }

    pub fn id_for_tesseract(tess: &str) -> LanguageId {
        if tess.contains('+') {
            return tess
                .split('+')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .map(Self::id_for_tesseract)
                .collect::<Vec<_>>()
                .join("+");
        }
        CODES
            .iter()
            .find(|b| b.tesseract == tess)
            .map(|b| b.id.to_string())
            .unwrap_or_else(|| tess.to_string())
    }

    pub fn iso639_1(id: &str) -> String {
        if id.contains('+') {
            return "auto".to_string();
        }
        Self::find(id)
            .filter(|b| !b.iso639_1.is_empty())
            .map(|b| b.iso639_1.to_string())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn tesseract(id: &str) -> String {
        if id.contains('+') {
            return id
                .split('+')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .map(Self::tesseract)
                .collect::<Vec<_>>()
                .join("+");
        }
        Self::find(id)
            .filter(|b| !b.tesseract.is_empty())
            .map(|b| b.tesseract.to_string())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn name(id: &str) -> String {
        if id.contains('+') {
            return id
                .split('+')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .map(Self::name)
                .collect::<Vec<_>>()
                .join(" + ");
        }
        Self::find(id)
            .map(|b| b.name.to_string())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn is_same_language(text: &str, detected_source_lang: &str, target_lang: &str) -> bool {
        if text.trim().is_empty() || target_lang.is_empty() {
            return false;
        }
        let s = analyze_text(text);
        if s.letters == 0 {
            return false;
        }

        let target_iso = Self::iso639_1(target_lang);
        let source_iso = if detected_source_lang.is_empty() {
            "auto".to_string()
        } else {
            Self::iso639_1(detected_source_lang)
        };
        let same_or_auto = source_iso == target_iso || source_iso == "auto";

        if target_iso == "vi" {
            if s.latin <= (s.letters * 2) / 3 {
                return false;
            }
            if s.vietnamese_unique > 0 && same_or_auto {
                return true;
            }
            return source_iso == "vi" && s.vietnamese > 0;
        }
        if target_iso == "ja" {
            if s.kana > 0 {
                return true;
            }
            return s.han > s.letters / 2 && source_iso == "ja";
        }
        if target_iso == "ko" {
            return s.hangul > s.letters / 3;
        }
        if target_iso.starts_with("zh") {
            if s.kana > 0 || s.hangul > 0 {
                return false;
            }
            if s.han > s.letters / 3 {
                return !source_iso.starts_with("zh") || source_iso == target_iso;
            }
            return false;
        }
        if is_cyrillic_language(target_lang, &target_iso) {
            return s.cyrillic > s.letters / 3 && same_or_auto;
        }
        if is_arabic_script_language(&target_iso) {
            return s.arabic > s.letters / 3 && same_or_auto;
        }
        if target_iso == "th" {
            return s.thai > s.letters / 3;
        }
        if target_iso == "el" {
            return s.greek > s.letters / 3;
        }
        if target_iso == "he" || target_iso == "yi" {
            return s.hebrew > s.letters / 3 && same_or_auto;
        }
        if is_devanagari_language(&target_iso) {
            return s.devanagari > s.letters / 3 && same_or_auto;
        }
        if target_iso == "en" {
            return source_iso == "en" && s.latin == s.letters && s.non_ascii_letters == 0;
        }

        source_iso == target_iso && s.latin > (s.letters * 2) / 3 && s.vietnamese_unique == 0
    }

    pub fn score_recognized_text(
        text: &str,
        lang_id: &str,
        confidence: i32,
        image_size: Option<Size>,
    ) -> f64 {
        if text.trim().is_empty() || confidence <= 0 {
            return -1.0;
        }
        let s = analyze_text(text);
        if s.non_space == 0 || s.letters_or_digits == 0 {
            return 0.0;
        }

        let valid_ratio = s.letters_or_digits as f64 / s.non_space as f64;
        let mut score = confidence as f64 * (0.5 + 0.5 * valid_ratio);

        let iso = Self::iso639_1(lang_id);
        if iso == "vi" {
            if s.vietnamese_unique > 0 && confidence >= 70 {
                score += 5.0;
            } else if s.vietnamese == 0 {
                score -= 1.5;
            }
        } else if iso == "ja" {
            if s.kana > 0 && confidence >= 65 {
                score += 5.0;
            } else if s.kana == 0 && s.han == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if iso.starts_with("zh") {
            if s.han == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if iso == "ko" {
            if s.hangul == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if is_cyrillic_language(lang_id, &iso) {
            if s.cyrillic == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if is_arabic_script_language(&iso) {
            if s.arabic == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if iso == "th" {
            if s.thai == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if iso == "el" {
            if s.greek == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if iso == "he" || iso == "yi" {
            if s.hebrew == 0 && s.letters > 0 {
                score -= 4.0;
            }
        } else if is_devanagari_language(&iso) && s.devanagari == 0 && s.letters > 0 {
            score -= 4.0;
        }

        if let Some(sz) = image_size {
            if lang_id.ends_with("_vert") && sz.is_valid() {
                if sz.width as f64 > sz.height as f64 * 1.2 {
                    score -= 10.0;
                } else if sz.height as f64 > sz.width as f64 * 1.5 {
                    score += 3.0;
                }
            }
        }

        score
    }
}

#[derive(Default)]
struct TextStats {
    non_space: usize,
    letters_or_digits: usize,
    letters: usize,
    latin: usize,
    non_ascii_letters: usize,
    cyrillic: usize,
    han: usize,
    kana: usize,
    hangul: usize,
    arabic: usize,
    thai: usize,
    greek: usize,
    hebrew: usize,
    devanagari: usize,
    vietnamese: usize,
    vietnamese_unique: usize,
}

fn analyze_text(text: &str) -> TextStats {
    let mut s = TextStats::default();
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        s.non_space += 1;
        if ch.is_alphanumeric() {
            s.letters_or_digits += 1;
        }
        if !ch.is_alphabetic() {
            continue;
        }
        s.letters += 1;
        if (ch as u32) > 127 {
            s.non_ascii_letters += 1;
            if VIETNAMESE_CHARS.contains(ch) {
                s.vietnamese += 1;
                if VIETNAMESE_UNIQUE_CHARS.contains(ch) {
                    s.vietnamese_unique += 1;
                }
            }
        }
        match ch.script() {
            Script::Latin => s.latin += 1,
            Script::Cyrillic => s.cyrillic += 1,
            Script::Han => s.han += 1,
            Script::Hiragana | Script::Katakana => s.kana += 1,
            Script::Hangul => s.hangul += 1,
            Script::Arabic => s.arabic += 1,
            Script::Thai => s.thai += 1,
            Script::Greek => s.greek += 1,
            Script::Hebrew => s.hebrew += 1,
            Script::Devanagari => s.devanagari += 1,
            _ => {}
        }
    }
    s
}

fn is_cyrillic_language(lang_id: &str, iso: &str) -> bool {
    if lang_id == "srp_latn" {
        return false;
    }
    if lang_id.ends_with("_cyrl") {
        return true;
    }
    matches!(
        iso,
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "mn" | "tg" | "tt"
    )
}

fn is_arabic_script_language(iso: &str) -> bool {
    matches!(iso, "ar" | "fa" | "ur" | "ps" | "ug" | "sd")
}

fn is_devanagari_language(iso: &str) -> bool {
    matches!(iso, "hi" | "mr" | "ne" | "sa")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_identifiers() {
        let auto_id = LanguageCodes::auto_language_id();
        assert_eq!("auto", auto_id);
        assert!(LanguageCodes::is_auto(auto_id));
        assert!(LanguageCodes::is_auto(LanguageCodes::any_language_id()));
        assert!(!LanguageCodes::is_auto("eng"));
        assert_eq!("auto", LanguageCodes::iso639_1(auto_id));
        assert_eq!("auto", LanguageCodes::iso639_1("eng+vie"));
        assert_eq!(auto_id, LanguageCodes::id_for_name(&LanguageCodes::name(auto_id)));
    }

    #[test]
    fn is_same_language_skip_check() {
        let vi_text = "Không thể kết nối tới máy chủ";
        assert!(LanguageCodes::is_same_language(vi_text, "vie", "vie"));
        assert!(LanguageCodes::is_same_language(vi_text, "auto", "vie"));
        assert!(!LanguageCodes::is_same_language(vi_text, "vie", "eng"));

        let en_text = "Cannot connect to server";
        assert!(!LanguageCodes::is_same_language(en_text, "eng", "vie"));
        assert!(!LanguageCodes::is_same_language(en_text, "vie", "vie"));
        assert!(LanguageCodes::is_same_language(en_text, "eng", "eng"));

        let accented_fr = "Café déjà";
        assert!(!LanguageCodes::is_same_language(accented_fr, "eng", "eng"));
        assert!(!LanguageCodes::is_same_language(accented_fr, "fra", "vie"));
        assert!(!LanguageCodes::is_same_language(accented_fr, "auto", "vie"));
        assert!(LanguageCodes::is_same_language(accented_fr, "fra", "fra"));

        let en_loanword = "Update your résumé";
        assert!(!LanguageCodes::is_same_language(en_loanword, "eng", "vie"));
        assert!(!LanguageCodes::is_same_language(en_loanword, "auto", "vie"));

        let ja_with_noise = "設定を開く é";
        assert!(!LanguageCodes::is_same_language(ja_with_noise, "auto", "vie"));

        let vi_shared = "Xin chào";
        assert!(LanguageCodes::is_same_language(vi_shared, "vie", "vie"));

        let ja_kana = "設定を開く";
        assert!(LanguageCodes::is_same_language(ja_kana, "jpn", "jpn"));
        assert!(!LanguageCodes::is_same_language(ja_kana, "jpn", "chi_sim"));
        assert!(!LanguageCodes::is_same_language(ja_kana, "jpn", "vie"));

        let ja_kanji = "設定";
        assert!(LanguageCodes::is_same_language(ja_kanji, "jpn", "jpn"));
        assert!(!LanguageCodes::is_same_language(ja_kanji, "chi_sim", "jpn"));

        let ko_text = "안녕하세요";
        assert!(LanguageCodes::is_same_language(ko_text, "kor", "kor"));
        assert!(!LanguageCodes::is_same_language(ko_text, "kor", "eng"));
    }

    #[test]
    fn score_recognized_text_cases() {
        let vie_score = LanguageCodes::score_recognized_text("Bạn", "vie", 90, None);
        let eng_lookalike = LanguageCodes::score_recognized_text("Ban", "eng", 92, None);
        assert!(vie_score > eng_lookalike);

        let eng_clean = LanguageCodes::score_recognized_text("Settings", "eng", 92, None);
        let vie_on_eng = LanguageCodes::score_recognized_text("Settings", "vie", 92, None);
        let jpn_on_eng = LanguageCodes::score_recognized_text("Settings", "jpn", 93, None);
        assert!(eng_clean > vie_on_eng);
        assert!(eng_clean > jpn_on_eng);

        assert_eq!(0.0, LanguageCodes::score_recognized_text("=~|^%", "eng", 50, None));

        let ja_text = "設定を開く";
        assert!(
            LanguageCodes::score_recognized_text(ja_text, "jpn", 88, None)
                > LanguageCodes::score_recognized_text(ja_text, "chi_sim", 88, None)
        );

        assert!(
            LanguageCodes::score_recognized_text(ja_text, "jpn", 85, Some(Size::new(400, 60)))
                > LanguageCodes::score_recognized_text(
                    ja_text,
                    "jpn_vert",
                    85,
                    Some(Size::new(400, 60))
                )
        );
    }
}
