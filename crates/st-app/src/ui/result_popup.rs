use egui::{Color32, ColorImage, FontId, RichText, TextureHandle, Vec2, ViewportCommand};
use image::RgbaImage;
use st_core::{LanguageCodes, LanguageId, Rect, Settings, Task};
use std::sync::Arc;

pub enum ResultAction {
    HideAll,
    CopyText(Task),
    CopyImage(Arc<RgbaImage>),
    Edit(Task),
    NewCapture,
    RepeatCapture,
}

pub struct ResultPopupState {
    id: usize,
    task: Task,
    texture: Option<TextureHandle>,
    /// Frame 0: measure exact laid-out height hidden; Frame 1: resize & show cleanly.
    stage: u8,
    measured_size: Vec2,
    ever_focused: bool,
    context_menu_open: bool,
    outer_rect_px: Rect,
}

impl ResultPopupState {
    pub fn new(id: usize, task: Task) -> Self {
        let cap_w = task.captured.as_ref().map(|i| i.width() as i32).unwrap_or(280);
        let cap_h = task.captured.as_ref().map(|i| i.height() as i32).unwrap_or(80);
        let initial_rect = Rect::new(
            task.capture_point.x,
            task.capture_point.y,
            cap_w.max(120),
            cap_h + 60,
        );
        Self {
            id,
            task,
            texture: None,
            stage: 0,
            measured_size: Vec2::new(cap_w.max(120) as f32, (cap_h + 60) as f32),
            ever_focused: false,
            context_menu_open: false,
            outer_rect_px: initial_rect,
        }
    }

    pub fn outer_rect_px(&self) -> Rect {
        self.outer_rect_px
    }

    pub fn is_context_menu_open(&self) -> bool {
        self.context_menu_open
    }

    pub fn show(&mut self, ctx: &egui::Context, settings: &Settings) -> Option<ResultAction> {
        let mut action: Option<ResultAction> = None;

        // Convert physical capture coordinates & image dimensions to egui logical points
        // so the captured image renders at exact 1:1 native pixel scale aligned over the source!
        let ppp = ctx.pixels_per_point().max(1.0);
        let cap_w_pt = self
            .task
            .captured
            .as_ref()
            .map(|i| i.width() as f32 / ppp)
            .unwrap_or(280.0);
        let cap_h_pt = self
            .task
            .captured
            .as_ref()
            .map(|i| i.height() as f32 / ppp)
            .unwrap_or(80.0);

        let border = 1.0_f32;
        let pad_x = 6.0_f32;
        let pad_y = 4.0_f32;

        // Match original C++ ResultWidget: width is at least exact captured image width
        // (no artificial 680px cap that shrinks wide captures!)
        let target_w = cap_w_pt.max(180.0) + border * 2.0;
        let init_h = if self.stage == 0 {
            // Give generous temporary height on hidden measurement frame so text doesn't clip
            (cap_h_pt + 400.0).max(240.0)
        } else {
            self.measured_size.y.max(40.0)
        };

        // Align top-left of captured image exactly with original capture point
        let pos_x = (self.task.capture_point.x as f32 / ppp - border).max(0.0);
        let pos_y = (self.task.capture_point.y as f32 / ppp - border).max(0.0);

        let vp_id = egui::ViewportId::from_hash_of(("st_result_popup", self.id, self.task.generation));
        let builder = egui::ViewportBuilder::default()
            .with_title("Translation Result")
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(self.stage >= 2)
            .with_position([pos_x, pos_y])
            .with_inner_size([target_w, init_h]);

        let bg = Color32::from_rgb(
            settings.background_color[0],
            settings.background_color[1],
            settings.background_color[2],
        );
        let fg = Color32::from_rgb(
            settings.font_color[0],
            settings.font_color[1],
            settings.font_color[2],
        );
        let font_sz = settings.font_size as f32;

        ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
            let vppp = vctx.pixels_per_point().max(1.0);
            if let Some(or) = vctx.input(|i| i.viewport().outer_rect) {
                self.outer_rect_px = Rect::new(
                    (or.min.x * vppp).round() as i32,
                    (or.min.y * vppp).round() as i32,
                    (or.width() * vppp).round() as i32,
                    (or.height() * vppp).round() as i32,
                );
            } else {
                self.outer_rect_px = Rect::new(
                    (pos_x * vppp).round() as i32,
                    (pos_y * vppp).round() as i32,
                    (target_w * vppp).round() as i32,
                    (init_h * vppp).round() as i32,
                );
            }

            if self.stage >= 2 {
                let is_focused = vctx.input(|i| i.viewport().focused.unwrap_or(false));
                if is_focused {
                    self.ever_focused = true;
                } else if self.ever_focused && !self.context_menu_open {
                    action = Some(ResultAction::HideAll);
                }
            }

            if vctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                action = Some(ResultAction::HideAll);
            }

            if self.texture.is_none() && settings.show_captured {
                if let Some(ref img) = self.task.captured {
                    let size = [img.width() as usize, img.height() as usize];
                    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                    self.texture = Some(vctx.load_texture(
                        format!("result_cap_{}", self.id),
                        color_img,
                        egui::TextureOptions::NEAREST,
                    ));
                }
            }

            let mut content_h = 0.0_f32;
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(egui::Stroke::new(border, Color32::from_gray(80)))
                        .inner_margin(0.0),
                )
                .show(vctx, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let inner = ui.vertical(|ui| {
                        // 1. Captured image at exact 1:1 native pixel dimensions (no top bar offset!)
                        if settings.show_captured {
                            if let Some(ref tex) = self.texture {
                                ui.image((tex.id(), Vec2::new(cap_w_pt, cap_h_pt)));
                            }
                        }

                        // 2. Recognized & Translated text tightly fitted below image
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8))
                            .show(ui, |ui| {
                                ui.set_width((target_w - border * 2.0 - pad_x * 2.0).max(80.0));
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                                ui.vertical_centered(|ui| {
                                    let got_translation = !self.task.translated.is_empty();
                                    if settings.show_recognized || !got_translation {
                                        let rec_resp = ui.label(
                                            RichText::new(&self.task.corrected)
                                                .color(fg)
                                                .font(FontId::proportional(font_sz)),
                                        );
                                        if self.task.recognized != self.task.corrected {
                                            rec_resp.on_hover_text(format!(
                                                "Without correction:\n{}",
                                                self.task.recognized
                                            ));
                                        }
                                    }

                                    if got_translation {
                                        if settings.show_recognized {
                                            ui.separator();
                                        }
                                        let tr_resp = ui.label(
                                            RichText::new(&self.task.translated)
                                                .color(fg)
                                                .font(FontId::proportional(font_sz)),
                                        );
                                        if !self.task.used_translator.is_empty() {
                                            tr_resp.on_hover_text(format!(
                                                "Translated by: {}",
                                                self.task.used_translator
                                            ));
                                        }
                                    }
                                });
                            });
                    });

                    content_h = inner.response.rect.height() + border * 2.0;

                    let menu_resp = inner.response.context_menu(|ui| {
                        if ui.button("Copy text").clicked() {
                            action = Some(ResultAction::CopyText(self.task.clone()));
                            ui.close_menu();
                        }
                        if let Some(ref img) = self.task.captured {
                            if ui.button("Copy image").clicked() {
                                action = Some(ResultAction::CopyImage(img.clone()));
                                ui.close_menu();
                            }
                        }
                        if ui.button("Edit & Retranslate...").clicked() {
                            action = Some(ResultAction::Edit(self.task.clone()));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("New capture").clicked() {
                            action = Some(ResultAction::NewCapture);
                            ui.close_menu();
                        }
                        if ui.button("Repeat capture").clicked() {
                            action = Some(ResultAction::RepeatCapture);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Close (Esc)").clicked() {
                            action = Some(ResultAction::HideAll);
                            ui.close_menu();
                        }
                    });
                    self.context_menu_open = menu_resp.is_some();
                });

            // 2-stage exact auto-fit & reveal:
            // Stage 0 -> record exact measured height & resize while still hidden
            // Stage 1 -> reveal & focus with exact tight dimensions (zero empty black void!)
            if self.stage == 0 {
                let exact_h = content_h.clamp(40.0, 900.0);
                self.measured_size = Vec2::new(target_w, exact_h);
                self.stage = 1;
                vctx.send_viewport_cmd(ViewportCommand::InnerSize(self.measured_size));
                vctx.request_repaint();
            } else if self.stage == 1 {
                self.stage = 2;
                vctx.send_viewport_cmd(ViewportCommand::Visible(true));
                vctx.send_viewport_cmd(ViewportCommand::Focus);
                vctx.request_repaint();
            }
        });

        action
    }
}

pub struct ResultEditorState {
    task: Task,
    installed_langs: Vec<LanguageId>,
    target_langs: Vec<LanguageId>,
}

impl ResultEditorState {
    pub fn new(task: Task, installed_langs: Vec<LanguageId>) -> Self {
        Self {
            task,
            installed_langs,
            target_langs: LanguageCodes::target_language_ids(),
        }
    }

    /// Returns `Some(Ok(task))` to re-translate, `Some(Err(()))` if closed, `None` while open.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Result<Task, ()>> {
        let mut outcome: Option<Result<Task, ()>> = None;
        let vp_id = egui::ViewportId::from_hash_of("st_result_editor");

        ctx.show_viewport_immediate(
            vp_id,
            egui::ViewportBuilder::default()
                .with_title("Edit & Retranslate")
                .with_inner_size([440.0, 300.0])
                .with_always_on_top(),
            |vctx, _class| {
                if vctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                    outcome = Some(Err(()));
                }
                egui::CentralPanel::default().show(vctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Source:");
                        egui::ComboBox::from_id_salt("edit_src")
                            .selected_text(LanguageCodes::name(self.task.effective_source_language()))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.task.source_language, "auto".into(), "Auto");
                                for lang in &self.installed_langs {
                                    if ui
                                        .selectable_value(
                                            &mut self.task.source_language,
                                            lang.clone(),
                                            LanguageCodes::name(lang),
                                        )
                                        .clicked()
                                    {
                                        self.task.detected_language = lang.clone();
                                    }
                                }
                            });

                        ui.label("Target:");
                        egui::ComboBox::from_id_salt("edit_tgt")
                            .selected_text(LanguageCodes::name(&self.task.target_language))
                            .show_ui(ui, |ui| {
                                for lang in &self.target_langs {
                                    ui.selectable_value(
                                        &mut self.task.target_language,
                                        lang.clone(),
                                        LanguageCodes::name(lang),
                                    );
                                }
                            });
                    });

                    ui.add_space(6.0);
                    ui.label("Text to translate:");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.task.corrected)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Translate").clicked() {
                            let mut next = self.task.clone();
                            next.translated.clear();
                            next.error.clear();
                            next.translator_errors.clear();
                            outcome = Some(Ok(next));
                        }
                        if ui.button("Close").clicked() {
                            outcome = Some(Err(()));
                        }
                    });
                });
            },
        );

        outcome
    }
}
