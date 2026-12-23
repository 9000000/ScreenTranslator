use egui::{Color32, ColorImage, FontId, RichText, TextureHandle, ViewportCommand};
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
    primed: bool,
    focused_once: bool,
    ever_focused: bool,
    context_menu_open: bool,
    outer_rect_px: Rect,
}

impl ResultPopupState {
    pub fn new(id: usize, task: Task) -> Self {
        let initial_rect = Rect::new(
            task.capture_point.x.max(16),
            task.capture_point.y.max(16),
            300,
            140,
        );
        Self {
            id,
            task,
            texture: None,
            primed: false,
            focused_once: false,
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

        let cap_w = self
            .task
            .captured
            .as_ref()
            .map(|i| i.width() as f32)
            .unwrap_or(280.0);
        let cap_h = self
            .task
            .captured
            .as_ref()
            .map(|i| i.height() as f32)
            .unwrap_or(80.0);

        let est_w = cap_w.clamp(250.0, 680.0);
        let text_lines = (self.task.corrected.len() + self.task.translated.len()) as f32 / 36.0;
        let est_h = (if settings.show_captured { cap_h } else { 0.0 }
            + (text_lines.max(2.0) * (settings.font_size as f32 + 6.0))
            + 68.0)
            .clamp(96.0, 620.0);

        let pos_x = (self.task.capture_point.x as f32).max(16.0);
        let pos_y = (self.task.capture_point.y as f32).max(16.0);

        let vp_id = egui::ViewportId::from_hash_of(("st_result_popup", self.id, self.task.generation));
        let builder = egui::ViewportBuilder::default()
            .with_title("Translation Result")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(self.primed)
            .with_position([pos_x, pos_y])
            .with_inner_size([est_w, est_h]);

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
            let ppp = vctx.pixels_per_point().max(1.0);
            if let Some(or) = vctx.input(|i| i.viewport().outer_rect) {
                self.outer_rect_px = Rect::new(
                    (or.min.x * ppp).round() as i32,
                    (or.min.y * ppp).round() as i32,
                    (or.width() * ppp).round() as i32,
                    (or.height() * ppp).round() as i32,
                );
            } else {
                self.outer_rect_px = Rect::new(
                    (pos_x * ppp).round() as i32,
                    (pos_y * ppp).round() as i32,
                    (est_w * ppp).round() as i32,
                    (est_h * ppp).round() as i32,
                );
            }

            if !self.primed {
                self.primed = true;
                vctx.request_repaint();
            } else if !self.focused_once {
                self.focused_once = true;
                vctx.send_viewport_cmd(ViewportCommand::Visible(true));
                vctx.send_viewport_cmd(ViewportCommand::Focus);
            }

            let is_focused = vctx.input(|i| i.viewport().focused.unwrap_or(false));
            if is_focused {
                self.ever_focused = true;
            } else if self.ever_focused && !self.context_menu_open {
                action = Some(ResultAction::HideAll);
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
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_gray(90)))
                        .inner_margin(8.0),
                )
                .show(vctx, |ui| {
                    // Compact top bar with Copy & Close buttons
                    ui.horizontal(|ui| {
                        if !self.task.used_translator.is_empty() {
                            ui.label(
                                RichText::new(&self.task.used_translator)
                                    .color(fg.gamma_multiply(0.65))
                                    .size(11.0),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text("Close (Esc)").clicked() {
                                action = Some(ResultAction::HideAll);
                            }
                            if ui.small_button("Copy").clicked() {
                                action = Some(ResultAction::CopyText(self.task.clone()));
                            }
                        });
                    });

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let resp = ui
                            .vertical_centered(|ui| {
                                if settings.show_captured {
                                    if let Some(ref tex) = self.texture {
                                        let max_w = ui.available_width();
                                        let sz = tex.size_vec2();
                                        let scale = if sz.x > max_w && sz.x > 0.0 {
                                            max_w / sz.x
                                        } else {
                                            1.0
                                        };
                                        ui.image((tex.id(), sz * scale));
                                        ui.add_space(4.0);
                                    }
                                }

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
                                    ui.separator();
                                    let tr_resp = ui.label(
                                        RichText::new(&self.task.translated)
                                            .color(fg)
                                            .strong()
                                            .font(FontId::proportional(font_sz)),
                                    );
                                    if !self.task.used_translator.is_empty() {
                                        tr_resp.on_hover_text(format!(
                                            "Translated by: {}",
                                            self.task.used_translator
                                        ));
                                    }
                                }
                            })
                            .response;

                        let menu_resp = resp.context_menu(|ui| {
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
                });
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
