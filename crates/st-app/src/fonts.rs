use egui::{FontData, FontDefinitions, FontFamily};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{debug, info};

static CJK_HAN_LOADED: AtomicBool = AtomicBool::new(false);
static CJK_HANGUL_LOADED: AtomicBool = AtomicBool::new(false);

/// Installs ONLY a single lightweight system font (~0.9 MB) at startup to cover
/// Latin, Vietnamese, Cyrillic, Greek, and Hebrew while keeping idle RAM minimal.
/// Heavy CJK fonts (13–20 MB each) are loaded lazily on demand.
pub fn install_base_unicode_font(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(target_os = "windows")]
    let candidates: &[(&str, &str)] = &[
        ("sys_primary", r"C:\Windows\Fonts\segoeui.ttf"),
        ("sys_primary", r"C:\Windows\Fonts\arial.ttf"),
    ];

    #[cfg(not(target_os = "windows"))]
    let candidates: &[(&str, &str)] = &[
        ("sys_primary", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        ("sys_primary", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ("sys_primary", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"),
    ];

    for (name, path_str) in candidates {
        let path = Path::new(path_str);
        if path.is_file() {
            if let Ok(bytes) = fs::read(path) {
                fonts
                    .font_data
                    .insert((*name).to_string(), Arc::new(FontData::from_owned(bytes)));
                let prop = fonts.families.entry(FontFamily::Proportional).or_default();
                prop.insert(0, (*name).to_string());
                debug!("Loaded base system font: {path_str}");
                ctx.set_fonts(fonts);
                return;
            }
        }
    }
}

/// Lazily loads CJK (Han/Kana) or Korean (Hangul) system fallback font ONLY when
/// text or target language actually requires it.
pub fn ensure_cjk_fonts_if_needed(ctx: &egui::Context, text: &str, lang_id: &str) {
    let need_han = lang_id.starts_with("chi")
        || lang_id.starts_with("jpn")
        || text.chars().any(is_han_or_kana);
    let need_hangul = lang_id.starts_with("kor") || text.chars().any(is_hangul);

    let load_han = need_han && !CJK_HAN_LOADED.swap(true, Ordering::SeqCst);
    let load_hangul = need_hangul && !CJK_HANGUL_LOADED.swap(true, Ordering::SeqCst);

    if !load_han && !load_hangul {
        return;
    }

    let mut fonts = FontDefinitions::default();
    // Re-attach base font so we don't lose it when updating FontDefinitions
    #[cfg(target_os = "windows")]
    let base_candidates = [r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf"];
    #[cfg(not(target_os = "windows"))]
    let base_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for p in base_candidates {
        if let Ok(bytes) = fs::read(p) {
            fonts
                .font_data
                .insert("sys_primary".to_string(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "sys_primary".to_string());
            break;
        }
    }

    let mut append_font = |key: &str, paths: &[&str]| {
        for p in paths {
            if Path::new(p).is_file() {
                if let Ok(bytes) = fs::read(p) {
                    fonts
                        .font_data
                        .insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
                    fonts
                        .families
                        .entry(FontFamily::Proportional)
                        .or_default()
                        .push(key.to_string());
                    info!("Lazily loaded CJK font: {p}");
                    break;
                }
            }
        }
    };

    if CJK_HAN_LOADED.load(Ordering::Relaxed) {
        #[cfg(target_os = "windows")]
        append_font("sys_cjk_han", &[r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\meiryo.ttc"]);
        #[cfg(not(target_os = "windows"))]
        append_font("sys_cjk_han", &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"]);
    }
    if CJK_HANGUL_LOADED.load(Ordering::Relaxed) {
        #[cfg(target_os = "windows")]
        append_font("sys_cjk_hangul", &[r"C:\Windows\Fonts\malgun.ttf"]);
        #[cfg(not(target_os = "windows"))]
        append_font("sys_cjk_hangul", &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"]);
    }

    ctx.set_fonts(fonts);
}

fn is_han_or_kana(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF // Hiragana & Katakana
        | 0x3400..=0x4DBF // CJK Unified Ideographs Ext A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}

fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)
}
