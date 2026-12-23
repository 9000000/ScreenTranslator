use arboard::{Clipboard, ImageData};
use image::RgbaImage;
use std::borrow::Cow;

pub fn copy_text(text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    cb.set_text(text.to_string())
        .map_err(|e| format!("Failed to copy text: {e}"))
}

pub fn copy_image(img: &RgbaImage) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    let data = ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: Cow::Borrowed(img.as_raw()),
    };
    cb.set_image(data)
        .map_err(|e| format!("Failed to copy image: {e}"))
}
