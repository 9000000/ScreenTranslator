use egui::{
    Color32, ColorImage, CornerRadius, CursorIcon, Pos2, Rect as EguiRect, Sense, Stroke,
    StrokeKind, TextureHandle, Vec2, ViewportCommand,
};
use st_core::{LanguageCodes, LanguageId, Rect, Settings};
use st_platform::ScreenSnapshot;

#[derive(Debug, Clone)]
pub struct CaptureArea {
    pub monitor_idx: usize,
    pub local_rect: Rect,
    pub source_language: LanguageId,
    pub target_language: LanguageId,
    pub use_hunspell: bool,
    pub locked: bool,
}

pub enum OverlayAction {
    Continue,
    Cancel,
    Process(Vec<CaptureArea>),
}

pub struct OverlayState {
    pub snapshot: ScreenSnapshot,
    areas: Vec<CaptureArea>,
    textures: Vec<Option<TextureHandle>>,
    /// 2-frame prime state per monitor: frame 0 uploads texture & paints hidden,
    /// frame 1 makes viewport visible & focuses it — completely eliminating OpenGL flash!
    primed: Vec<bool>,
    focused_once: Vec<bool>,
    drag_start: Option<(usize, Pos2)>,
    drag_current: Option<(usize, Pos2)>,
    editing_area_idx: Option<usize>,
    default_source: LanguageId,
    default_target: LanguageId,
    default_hunspell: bool,
    installed_langs: Vec<LanguageId>,
    target_langs: Vec<LanguageId>,
}

impl OverlayState {
    pub fn new(
        snapshot: ScreenSnapshot,
        locked_areas: Vec<CaptureArea>,
        settings: &Settings,
        installed_langs: Vec<LanguageId>,
    ) -> Self {
        let count = snapshot.monitors.len();
        Self {
            snapshot,
            areas: locked_areas,
            textures: vec![None; count],
            primed: vec![false; count],
            focused_once: vec![false; count],
            drag_start: None,
            drag_current: None,
            editing_area_idx: None,
            default_source: settings.source_language.clone(),
            default_target: settings.target_language.clone(),
            default_hunspell: settings.use_hunspell,
            installed_langs,
            target_langs: LanguageCodes::target_language_ids(),
        }
    }

    pub fn locked_areas(&self) -> Vec<CaptureArea> {
        self.areas.iter().filter(|a| a.locked).cloned().collect()
    }

    /// Handles global Escape cancellation (invoked even if OS blocked focus).
    /// Returns true if overlay itself should close.
    pub fn handle_escape(&mut self) -> bool {
        if self.editing_area_idx.is_some() {
            self.editing_area_idx = None;
            false
        } else {
            true
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> OverlayAction {
        let mut action = OverlayAction::Continue;
        let monitor_count = self.snapshot.monitors.len();

        for mon_idx in 0..monitor_count {
            let mon = self.snapshot.monitors[mon_idx].clone();
            let scale = mon.scale_factor.max(1.0);
            let logical_w = mon.image.width() as f32 / scale;
            let logical_h = mon.image.height() as f32 / scale;
            let logical_x = mon.rect.x as f32 / scale;
            let logical_y = mon.rect.y as f32 / scale;

            let is_primed = self.primed[mon_idx];
            let vp_id = egui::ViewportId::from_hash_of(("st_overlay", mon_idx));
            // `with_transparent(true)` prevents Windows DWM from switching to exclusive
            // DirectFlip fullscreen mode (which causes a full-monitor blink on open/close).
            // Starting with `with_visible(false)` on frame 0 ensures the first visible frame
            // already contains the frozen desktop texture (no black/white OpenGL flash).
            let builder = egui::ViewportBuilder::default()
                .with_title("ScreenTranslator Capture")
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_always_on_top()
                .with_taskbar(false)
                .with_visible(is_primed)
                .with_position([logical_x, logical_y])
                .with_inner_size([logical_w, logical_h]);

            ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
                if self.textures[mon_idx].is_none() {
                    let size = [mon.image.width() as usize, mon.image.height() as usize];
                    let color_img = ColorImage::from_rgba_unmultiplied(size, mon.image.as_raw());
                    let tex = vctx.load_texture(
                        format!("monitor_{mon_idx}"),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.textures[mon_idx] = Some(tex);
                }

                // Frame 0 -> Frame 1 transition: reveal after texture is uploaded and drawn
                if !self.primed[mon_idx] {
                    self.primed[mon_idx] = true;
                    vctx.request_repaint();
                } else if !self.focused_once[mon_idx] {
                    self.focused_once[mon_idx] = true;
                    vctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    if mon_idx == 0 {
                        vctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                }

                // Local keyboard shortcuts (works when focused; global Escape also wired in app.rs)
                if vctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    if self.handle_escape() {
                        action = OverlayAction::Cancel;
                    }
                }
                if vctx.input(|i| i.key_pressed(egui::Key::Enter)) && !self.areas.is_empty() {
                    action = OverlayAction::Process(self.areas.clone());
                }

                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(vctx, |ui| {
                        let full_rect = ui.max_rect();
                        let response = ui.allocate_rect(full_rect, Sense::click_and_drag());
                        let painter = ui.painter();

                        // 1. Frozen desktop background (opaque)
                        if let Some(ref tex) = self.textures[mon_idx] {
                            painter.image(
                                tex.id(),
                                full_rect,
                                EguiRect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }

                        // Gentle dim overlay so selection borders are easy to see
                        painter.rect_filled(full_rect, 0.0, Color32::from_black_alpha(38));

                        let ctrl_held = vctx.input(|i| i.modifiers.ctrl);
                        let hover_pos = vctx.input(|i| i.pointer.hover_pos());

                        // 2. Draw existing areas on this monitor
                        let mut clicked_area: Option<usize> = None;
                        let mut right_clicked_area: Option<usize> = None;
                        let mut hovering_area = false;

                        for (idx, area) in self.areas.iter().enumerate() {
                            if area.monitor_idx != mon_idx {
                                continue;
                            }
                            let r = local_px_to_egui_rect(area.local_rect, scale, full_rect.min);
                            if hover_pos.is_some_and(|p| r.contains(p)) {
                                hovering_area = true;
                            }

                            let stroke_color = if area.locked {
                                Color32::from_rgb(255, 190, 40)
                            } else {
                                Color32::from_rgb(60, 180, 255)
                            };
                            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(60, 180, 255, 28));
                            painter.rect_stroke(r, 0.0, Stroke::new(2.0_f32, stroke_color), StrokeKind::Outside);

                            let tag = format!(
                                "{}{} → {}",
                                if area.locked { "[LOCKED] " } else { "" },
                                area.source_language,
                                area.target_language
                            );
                            painter.text(
                                r.min + Vec2::new(4.0, -16.0),
                                egui::Align2::LEFT_TOP,
                                tag,
                                egui::FontId::proportional(12.0),
                                stroke_color,
                            );

                            if let Some(pos) = response.interact_pointer_pos() {
                                if r.contains(pos) {
                                    if response.clicked() {
                                        clicked_area = Some(idx);
                                    } else if response.secondary_clicked() {
                                        right_clicked_area = Some(idx);
                                    }
                                }
                            }
                        }

                        if self.editing_area_idx.is_none() {
                            vctx.set_cursor_icon(if hovering_area {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Crosshair
                            });
                        }

                        if let Some(idx) = clicked_area {
                            if self.editing_area_idx.is_none() {
                                action = OverlayAction::Process(vec![self.areas[idx].clone()]);
                            }
                        } else if let Some(idx) = right_clicked_area {
                            self.editing_area_idx = Some(idx);
                        } else if response.secondary_clicked() && self.editing_area_idx.is_none() {
                            // Right-click on empty desktop cancels capture immediately
                            action = OverlayAction::Cancel;
                        }

                        // 3. Drag-to-select new rectangle (only when editor modal is closed)
                        if self.editing_area_idx.is_none() {
                            if response.drag_started_by(egui::PointerButton::Primary) {
                                if let Some(pos) = response.interact_pointer_pos() {
                                    self.drag_start = Some((mon_idx, pos));
                                    self.drag_current = Some((mon_idx, pos));
                                }
                            }
                            if response.dragged_by(egui::PointerButton::Primary) {
                                if let Some(pos) = response.interact_pointer_pos() {
                                    self.drag_current = Some((mon_idx, pos));
                                }
                            }
                            if response.drag_stopped_by(egui::PointerButton::Primary) {
                                if let (Some((sm, p1)), Some((em, p2))) =
                                    (self.drag_start.take(), self.drag_current.take())
                                {
                                    if sm == mon_idx && em == mon_idx {
                                        let rect = egui_to_local_px_rect(p1, p2, scale, full_rect.min);
                                        if rect.width >= 6 && rect.height >= 6 {
                                            let area = CaptureArea {
                                                monitor_idx: mon_idx,
                                                local_rect: rect,
                                                source_language: self.default_source.clone(),
                                                target_language: self.default_target.clone(),
                                                use_hunspell: self.default_hunspell,
                                                locked: false,
                                            };
                                            if ctrl_held {
                                                self.areas.push(area);
                                            } else {
                                                action = OverlayAction::Process(vec![area]);
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Draw active drag preview
                        if let (Some((sm, p1)), Some((em, p2))) = (self.drag_start, self.drag_current) {
                            if sm == mon_idx && em == mon_idx {
                                let preview = EguiRect::from_two_pos(p1, p2);
                                painter.rect_filled(
                                    preview,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(80, 200, 255, 45),
                                );
                                painter.rect_stroke(
                                    preview,
                                    0.0,
                                    Stroke::new(2.0_f32, Color32::from_rgb(80, 220, 255)),
                                    StrokeKind::Outside,
                                );
                            }
                        }

                        // 4. Help HUD (dodges pointer to top-right if pointer is near top-left)
                        let help_size = Vec2::new(270.0, 108.0);
                        let top_left_hud = EguiRect::from_min_size(full_rect.min + Vec2::new(12.0, 12.0), help_size);
                        let hud_pos = if hover_pos.is_some_and(|p| top_left_hud.expand(16.0).contains(p)) {
                            Pos2::new(full_rect.max.x - help_size.x - 12.0, full_rect.min.y + 12.0)
                        } else {
                            top_left_hud.min
                        };

                        egui::Area::new(egui::Id::new(("st_overlay_hud", mon_idx)))
                            .fixed_pos(hud_pos)
                            .interactable(true)
                            .show(vctx, |ui| {
                                egui::Frame::new()
                                    .fill(Color32::from_black_alpha(195))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(8.0)
                                    .show(ui, |ui| {
                                        ui.colored_label(
                                            Color32::WHITE,
                                            "Drag: select region\nCtrl + Drag: keep selecting\nRight-click area: customize / lock\nEsc / Right-click empty: cancel",
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            if !self.areas.is_empty() && ui.small_button("Process all (Enter)").clicked() {
                                                action = OverlayAction::Process(self.areas.clone());
                                            }
                                            if ui.small_button("Cancel (Esc)").clicked() {
                                                action = OverlayAction::Cancel;
                                            }
                                        });
                                    });
                            });

                        // 5. Area customization popup (CaptureAreaEditor)
                        if let Some(edit_idx) = self.editing_area_idx {
                            if let Some(area) = self.areas.get_mut(edit_idx) {
                                if area.monitor_idx == mon_idx {
                                    let mut close_editor = false;
                                    let mut delete_area = false;
                                    egui::Window::new("Customize Capture Area")
                                        .collapsible(false)
                                        .resizable(false)
                                        .show(vctx, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label("Source:");
                                                egui::ComboBox::from_id_salt("area_src")
                                                    .selected_text(LanguageCodes::name(&area.source_language))
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut area.source_language,
                                                            "auto".to_string(),
                                                            "Auto",
                                                        );
                                                        for lang in &self.installed_langs {
                                                            ui.selectable_value(
                                                                &mut area.source_language,
                                                                lang.clone(),
                                                                LanguageCodes::name(lang),
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.horizontal(|ui| {
                                                ui.label("Target:");
                                                egui::ComboBox::from_id_salt("area_tgt")
                                                    .selected_text(LanguageCodes::name(&area.target_language))
                                                    .show_ui(ui, |ui| {
                                                        for lang in &self.target_langs {
                                                            ui.selectable_value(
                                                                &mut area.target_language,
                                                                lang.clone(),
                                                                LanguageCodes::name(lang),
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.checkbox(&mut area.use_hunspell, "Spell correction (Hunspell)");
                                            ui.checkbox(&mut area.locked, "Lock area (Save for Capture Saved Areas)");
                                            ui.separator();
                                            ui.horizontal(|ui| {
                                                if ui.button("OK").clicked() {
                                                    close_editor = true;
                                                }
                                                if ui.button("Delete area").clicked() {
                                                    delete_area = true;
                                                    close_editor = true;
                                                }
                                            });
                                        });
                                    if delete_area {
                                        self.areas.remove(edit_idx);
                                    }
                                    if close_editor {
                                        self.editing_area_idx = None;
                                    }
                                }
                            }
                        }
                    });
            });
        }

        action
    }
}

fn local_px_to_egui_rect(r: Rect, scale: f32, origin: Pos2) -> EguiRect {
    let min = Pos2::new(origin.x + r.x as f32 / scale, origin.y + r.y as f32 / scale);
    let max = Pos2::new(
        origin.x + (r.x + r.width) as f32 / scale,
        origin.y + (r.y + r.height) as f32 / scale,
    );
    EguiRect::from_min_max(min, max)
}

fn egui_to_local_px_rect(p1: Pos2, p2: Pos2, scale: f32, origin: Pos2) -> Rect {
    let min_x = ((p1.x.min(p2.x) - origin.x) * scale).round() as i32;
    let min_y = ((p1.y.min(p2.y) - origin.y) * scale).round() as i32;
    let max_x = ((p1.x.max(p2.x) - origin.x) * scale).round() as i32;
    let max_y = ((p1.y.max(p2.y) - origin.y) * scale).round() as i32;
    Rect::new(min_x, min_y, (max_x - min_x).max(0), (max_y - min_y).max(0))
}
