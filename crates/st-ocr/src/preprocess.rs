use image::{GrayImage, RgbaImage, imageops};
use imageproc::contrast::{ThresholdType, otsu_level, threshold};
use std::sync::Arc;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

#[derive(Debug, Clone)]
pub struct PreparedImage {
    pub gray: Arc<GrayImage>,
}

impl PreparedImage {
    pub fn width(&self) -> u32 {
        self.gray.width()
    }

    pub fn height(&self) -> u32 {
        self.gray.height()
    }

    pub fn as_raw(&self) -> &[u8] {
        self.gray.as_raw()
    }
}

fn available_memory_bytes() -> u64 {
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    sys.refresh_memory();
    sys.available_memory()
}

/// Computes upscale factor targeting ~500 DPI equivalent (capped for memory and sanity),
/// mirroring `getScale()` in `src/ocr/tesseract.cpp`.
pub fn compute_scale(width: u32, height: u32, dpi: f64) -> f64 {
    if width == 0 || height == 0 || dpi <= 0.0 {
        return 1.0;
    }
    // Cap preferred scale at 3.5x so tiny high-res crops stay sharp without bloating memory
    let preferred = (500.0 / dpi).clamp(1.0, 3.5);
    if preferred <= 1.05 {
        return 1.0;
    }

    let max_dim = 8192.0;
    let max_x = max_dim / (width as f64);
    let max_y = max_dim / (height as f64);
    let mut scale = preferred.min(max_x).min(max_y);

    let avail = available_memory_bytes() as f64 * 0.5;
    let base_bytes = (width as f64) * (height as f64);
    if avail > 0.0 && base_bytes > 0.0 {
        let max_mem_scale = (avail / base_bytes).sqrt();
        scale = scale.min(max_mem_scale);
    }

    scale.max(1.0)
}

/// Computes the dark-pixel ratio along all 4 borders of a binary image (0 = dark, 255 = light).
fn border_dark_ratio(binary: &GrayImage) -> f32 {
    let (w, h) = binary.dimensions();
    if w == 0 || h == 0 {
        return 0.0;
    }

    let line_dark = |iter: Box<dyn Iterator<Item = u8> + '_>| -> f32 {
        let mut dark = 0u64;
        let mut total = 0u64;
        for px in iter {
            total += 1;
            if px == 0 {
                dark += 1;
            }
        }
        if total == 0 {
            0.0
        } else {
            dark as f32 / total as f32
        }
    };

    let top = line_dark(Box::new((0..w).map(|x| binary.get_pixel(x, 0)[0])));
    let bottom = line_dark(Box::new((0..w).map(|x| binary.get_pixel(x, h - 1)[0])));
    let left = line_dark(Box::new((0..h).map(|y| binary.get_pixel(0, y)[0])));
    let right = line_dark(Box::new((0..h).map(|y| binary.get_pixel(w - 1, y)[0])));

    (top + bottom + left + right) / 4.0
}

/// Pure-Rust 6-step OCR preprocessing pipeline mirroring `prepareImage()` in `src/ocr/tesseract.cpp`:
/// 1. Convert RGBA -> Grayscale
/// 2. Upscale small/low-DPI captures using linear interpolation
/// 3. Preliminary Otsu threshold + border check -> auto-invert dark backgrounds
/// 4. Unsharp masking to sharpen glyph edges
/// 5. Final Otsu binarization
pub fn prepare_image(source: &RgbaImage, dpi: f64) -> PreparedImage {
    let mut gray = imageops::grayscale(source);

    let scale = compute_scale(gray.width(), gray.height(), dpi);
    if scale > 1.05 {
        let new_w = ((gray.width() as f64) * scale).round().max(1.0) as u32;
        let new_h = ((gray.height() as f64) * scale).round().max(1.0) as u32;
        gray = imageops::resize(&gray, new_w, new_h, imageops::FilterType::Triangle);
    }

    // Check if background is dark using Otsu on border lines
    let level1 = otsu_level(&gray);
    let test_bin = threshold(&gray, level1, ThresholdType::Binary);
    if border_dark_ratio(&test_bin) > 0.5 {
        for px in gray.pixels_mut() {
            px[0] = 255 - px[0];
        }
    }

    // Sharpen edges before final binarization
    gray = imageops::unsharpen(&gray, 1.5, 5);

    // Final binarization
    let level2 = otsu_level(&gray);
    let bin = threshold(&gray, level2, ThresholdType::Binary);

    PreparedImage {
        gray: Arc::new(bin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn dark_background_is_inverted_to_white_background() {
        // Dark background (rgb 15,15,15) with bright white rectangle in center
        let mut img = RgbaImage::from_pixel(120, 40, Rgba([15, 15, 15, 255]));
        for y in 12..28 {
            for x in 30..90 {
                img.put_pixel(x, y, Rgba([245, 245, 245, 255]));
            }
        }
        let prepared = prepare_image(&img, 500.0);
        // After auto-invert, corners (background) should be white (255), center (text) dark (0)
        assert_eq!(prepared.gray.get_pixel(0, 0)[0], 255);
        assert_eq!(prepared.gray.get_pixel(60, 20)[0], 0);
    }

    #[test]
    fn light_background_stays_white_background() {
        let mut img = RgbaImage::from_pixel(120, 40, Rgba([245, 245, 245, 255]));
        for y in 12..28 {
            for x in 30..90 {
                img.put_pixel(x, y, Rgba([15, 15, 15, 255]));
            }
        }
        let prepared = prepare_image(&img, 500.0);
        assert_eq!(prepared.gray.get_pixel(0, 0)[0], 255);
        assert_eq!(prepared.gray.get_pixel(60, 20)[0], 0);
    }

    #[test]
    fn low_dpi_image_is_upscaled() {
        let img = RgbaImage::from_pixel(100, 30, Rgba([255, 255, 255, 255]));
        let prepared = prepare_image(&img, 96.0);
        assert!(prepared.width() > 200);
        assert!(prepared.height() > 60);
    }
}
