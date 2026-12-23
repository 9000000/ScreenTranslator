use image::RgbaImage;
use st_core::Rect;
use std::sync::Arc;
use xcap::Monitor;

#[derive(Debug, Clone)]
pub struct CapturedMonitor {
    pub id: u32,
    pub name: String,
    pub rect: Rect,
    pub scale_factor: f32,
    pub image: Arc<RgbaImage>,
}

#[derive(Debug, Clone)]
pub struct ScreenSnapshot {
    pub monitors: Vec<CapturedMonitor>,
    pub virtual_bounds: Rect,
}

impl ScreenSnapshot {
    /// Crops a rectangle in a specific monitor's local pixel coordinates.
    pub fn crop_monitor(&self, monitor_idx: usize, local_rect: Rect) -> Option<RgbaImage> {
        let mon = self.monitors.get(monitor_idx)?;
        let img = &mon.image;
        let x = local_rect.x.max(0) as u32;
        let y = local_rect.y.max(0) as u32;
        let max_w = img.width().saturating_sub(x);
        let max_h = img.height().saturating_sub(y);
        let w = (local_rect.width.max(0) as u32).min(max_w);
        let h = (local_rect.height.max(0) as u32).min(max_h);
        if w == 0 || h == 0 {
            return None;
        }
        Some(image::imageops::crop_imm(img.as_ref(), x, y, w, h).to_image())
    }
}

pub fn capture_all_monitors() -> Result<ScreenSnapshot, String> {
    let raw_monitors = Monitor::all().map_err(|e| format!("Failed to enumerate monitors: {e}"))?;
    if raw_monitors.is_empty() {
        return Err("No monitors detected".to_string());
    }

    let mut monitors = Vec::with_capacity(raw_monitors.len());
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;

    for mon in raw_monitors {
        let img = mon
            .capture_image()
            .map_err(|e| format!("Failed to capture monitor: {e}"))?;
        let x = mon.x();
        let y = mon.y();
        let w = mon.width() as i32;
        let h = mon.height() as i32;
        let scale = mon.scale_factor();

        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + w);
        max_y = max_y.max(y + h);

        monitors.push(CapturedMonitor {
            id: mon.id(),
            name: mon.name().to_string(),
            rect: Rect::new(x, y, w, h),
            scale_factor: scale,
            image: Arc::new(img),
        });
    }

    let virtual_bounds = Rect::new(
        min_x,
        min_y,
        (max_x - min_x).max(1),
        (max_y - min_y).max(1),
    );

    Ok(ScreenSnapshot {
        monitors,
        virtual_bounds,
    })
}
