use egui::{Color32, RichText};
use st_core::{
    LanguageCodes, LanguageId, ProxyType, ResultMode, Settings, SettingsValidator, Substitution,
    ValidationError,
};
use st_translate::{ProviderMeta, provider_requires_api_key};
use st_updater::{ComponentState, UpdateComponent, UpdateManifest};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Recognition,
    Correction,
    Translation,
    Representation,
    Update,
    Help,
}

impl Page {
    const ALL: [Page; 7] = [
        Page::General,
        Page::Recognition,
        Page::Correction,
        Page::Translation,
        Page::Representation,
        Page::Update,
        Page::Help,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Recognition => "Recognition",
            Page::Correction => "Correction",
            Page::Translation => "Translation",
            Page::Representation => "Representation",
            Page::Update => "Update",
            Page::Help => "Help",
        }
    }
}

pub enum SettingsAction {
    None,
    Cancel,
    Save(Settings),
    FetchManifest,
    InstallComponent(UpdateComponent),
    RemoveComponent(UpdateComponent),
    TestProvider {
        provider_id: String,
        draft_settings: Settings,
    },
}

pub struct SettingsWindowState {
    draft: Settings,
    page: Page,
    installed_langs: Vec<LanguageId>,
    target_langs: Vec<LanguageId>,
    provider_metas: Vec<ProviderMeta>,

    // Inline provider config & testing
    configuring_provider: Option<String>,
    provider_test_status: HashMap<String, Result<String, String>>,
    testing_provider: Option<String>,

    // New substitution inputs
    new_sub_lang: String,
    new_sub_src: String,
    new_sub_tgt: String,

    // Updates state
    manifest: Option<UpdateManifest>,
    update_status: String,
    fetching_manifest: bool,
    download_progress: HashMap<String, f32>,
    update_filter: String,
    focused_once: bool,
}

impl SettingsWindowState {
    pub fn new(
        current: Settings,
        installed_langs: Vec<LanguageId>,
        provider_metas: Vec<ProviderMeta>,
    ) -> Self {
        Self {
            draft: current,
            page: Page::General,
            installed_langs,
            target_langs: LanguageCodes::target_language_ids(),
            provider_metas,
            configuring_provider: None,
            provider_test_status: HashMap::new(),
            testing_provider: None,
            new_sub_lang: "any".into(),
            new_sub_src: String::new(),
            new_sub_tgt: String::new(),
            manifest: None,
            update_status: "Click 'Check for updates' to load OCR/Hunspell packs.".into(),
            fetching_manifest: false,
            download_progress: HashMap::new(),
            update_filter: String::new(),
            focused_once: false,
        }
    }

    pub fn on_manifest_fetched(&mut self, res: Result<UpdateManifest, String>) {
        self.fetching_manifest = false;
        match res {
            Ok(m) => {
                self.update_status = if m.has_updates() {
                    "Updates available".into()
                } else {
                    "Manifest loaded — everything up to date".into()
                };
                self.manifest = Some(m);
            }
            Err(e) => {
                self.update_status = format!("Error: {e}");
            }
        }
    }

    pub fn set_download_progress(&mut self, component: &str, progress: f32) {
        self.download_progress
            .insert(component.to_string(), progress);
    }

    pub fn on_component_installed(
        &mut self,
        component: &str,
        result: Result<(), String>,
        installed_langs: Vec<LanguageId>,
    ) {
        self.download_progress.remove(component);
        self.installed_langs = installed_langs;
        if let Some(ref mut m) = self.manifest {
            m.refresh_states(env!("CARGO_PKG_VERSION"));
        }
        self.update_status = match result {
            Ok(()) => format!("Updated '{component}' successfully."),
            Err(e) => format!("Failed to update '{component}': {e}"),
        };
    }

    pub fn on_provider_tested(&mut self, provider_id: &str, result: Result<String, String>) {
        self.testing_provider = None;
        self.provider_test_status
            .insert(provider_id.to_string(), result);
    }

    pub fn show(&mut self, ctx: &egui::Context) -> SettingsAction {
        let mut action = SettingsAction::None;
        let vp_id = egui::ViewportId::from_hash_of("st_settings_window");

        let avail_ids: Vec<String> = self
            .provider_metas
            .iter()
            .map(|m| m.id.to_string())
            .collect();
        let validation_errors = SettingsValidator::check(
            &self.draft,
            &self.installed_langs,
            &avail_ids,
            provider_requires_api_key,
        );

        let page_has_error = |p: Page| -> bool {
            validation_errors.iter().any(|e| match (p, e) {
                (Page::Recognition, ValidationError::NoSourceInstalled | ValidationError::NoSourceSet) => true,
                (
                    Page::Translation,
                    ValidationError::NoTranslatorInstalled
                    | ValidationError::NoTranslatorSet
                    | ValidationError::NoTargetSet
                    | ValidationError::MissingApiKey(_),
                ) => true,
                _ => false,
            })
        };

        ctx.show_viewport_immediate(
            vp_id,
            egui::ViewportBuilder::default()
                .with_title("ScreenTranslator Settings")
                .with_inner_size([780.0, 540.0])
                .with_min_inner_size([640.0, 440.0]),
            |vctx, _class| {
                if !self.focused_once {
                    self.focused_once = true;
                    vctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    st_platform::win32_input::bring_window_to_front("ScreenTranslator Settings");
                }
                if vctx.input(|i| i.viewport().close_requested()) {
                    action = SettingsAction::Cancel;
                }

                egui::TopBottomPanel::bottom("settings_footer").show(vctx, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if let Some(first_err) = validation_errors.first() {
                            ui.colored_label(Color32::from_rgb(210, 60, 60), first_err.message());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Cancel").clicked() {
                                action = SettingsAction::Cancel;
                            }
                            if ui.button("OK (Save)").clicked() {
                                action = SettingsAction::Save(self.draft.clone());
                            }
                        });
                    });
                    ui.add_space(4.0);
                });

                egui::SidePanel::left("settings_nav")
                    .resizable(false)
                    .default_width(145.0)
                    .show(vctx, |ui| {
                        ui.add_space(6.0);
                        for p in Page::ALL {
                            let is_err = page_has_error(p);
                            let mut label = RichText::new(p.title()).size(14.0);
                            if is_err {
                                label = label.color(Color32::from_rgb(220, 60, 60));
                            }
                            if ui.selectable_label(self.page == p, label).clicked() {
                                self.page = p;
                            }
                        }
                    });

                egui::CentralPanel::default().show(vctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                        Page::General => self.ui_general(ui),
                        Page::Recognition => self.ui_recognition(ui),
                        Page::Correction => self.ui_correction(ui),
                        Page::Translation => {
                            if let Some(a) = self.ui_translation(ui) {
                                action = a;
                            }
                        }
                        Page::Representation => self.ui_representation(ui),
                        Page::Update => {
                            if let Some(a) = self.ui_update(ui) {
                                action = a;
                            }
                        }
                        Page::Help => self.ui_help(ui),
                    });
                });
            },
        );

        action
    }

    fn ui_general(&mut self, ui: &mut egui::Ui) {
        ui.heading("General & Hotkeys");
        ui.separator();

        egui::Grid::new("hotkeys_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Capture:");
                ui.text_edit_singleline(&mut self.draft.capture_hotkey);
                ui.end_row();

                ui.label("Repeat capture:");
                ui.text_edit_singleline(&mut self.draft.repeat_capture_hotkey);
                ui.end_row();

                ui.label("Capture saved areas:");
                ui.text_edit_singleline(&mut self.draft.capture_locked_hotkey);
                ui.end_row();

                ui.label("Show last result:");
                ui.text_edit_singleline(&mut self.draft.show_last_hotkey);
                ui.end_row();

                ui.label("Copy last to clipboard:");
                ui.text_edit_singleline(&mut self.draft.clipboard_hotkey);
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.checkbox(&mut self.draft.portable, "Portable mode (store settings & assets next to executable)");
        ui.checkbox(&mut self.draft.run_at_system_start, "Run at system startup");
        ui.checkbox(&mut self.draft.show_message_on_start, "Show notification on start");
        ui.checkbox(&mut self.draft.write_trace, "Enable verbose trace logging");

        ui.add_space(10.0);
        ui.heading("Network Proxy");
        ui.separator();
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.draft.proxy_type, ProxyType::System, "System");
            ui.radio_value(&mut self.draft.proxy_type, ProxyType::Disabled, "Disabled");
            ui.radio_value(&mut self.draft.proxy_type, ProxyType::Http, "HTTP");
            ui.radio_value(&mut self.draft.proxy_type, ProxyType::Socks5, "SOCKS5");
        });
        if matches!(self.draft.proxy_type, ProxyType::Http | ProxyType::Socks5) {
            egui::Grid::new("proxy_grid").num_columns(2).show(ui, |ui| {
                ui.label("Host:");
                ui.text_edit_singleline(&mut self.draft.proxy_host_name);
                ui.end_row();

                ui.label("Port:");
                ui.add(egui::DragValue::new(&mut self.draft.proxy_port).range(1..=65535));
                ui.end_row();

                ui.label("Username:");
                ui.text_edit_singleline(&mut self.draft.proxy_user);
                ui.end_row();

                ui.label("Password:");
                ui.add(egui::TextEdit::singleline(&mut self.draft.proxy_password).password(true));
                ui.end_row();
            });
            ui.checkbox(&mut self.draft.proxy_save_password, "Save proxy password");
        }
    }

    fn ui_recognition(&mut self, ui: &mut egui::Ui) {
        ui.heading("OCR Recognition (Tesseract 5)");
        ui.separator();

        if let Some(ver) = st_ocr::ffi::tesseract_version() {
            ui.label(format!("Loaded Tesseract runtime: {ver}"));
        } else {
            ui.colored_label(
                Color32::from_rgb(220, 120, 40),
                "Tesseract shared library not detected yet.",
            );
        }
        ui.label(format!("Tessdata folder: {}", self.draft.tessdata_path.display()));
        ui.add_space(8.0);

        if self.installed_langs.is_empty() {
            ui.colored_label(
                Color32::from_rgb(220, 60, 60),
                "No OCR language packs installed. Go to the Update tab to download recognizers (e.g. English, Vietnamese).",
            );
            return;
        }

        let mut is_auto = LanguageCodes::is_auto(&self.draft.source_language);
        if ui.checkbox(&mut is_auto, "Auto-detect language (score all installed packs)").changed() {
            if is_auto {
                self.draft.source_language = "auto".into();
            } else if let Some(first) = self.installed_langs.first() {
                self.draft.source_language = first.clone();
            }
        }

        ui.add_space(6.0);
        let mut selected: Vec<String> = if is_auto {
            Vec::new()
        } else {
            self.draft
                .source_language
                .split('+')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let mut changed = false;
        for lang in &self.installed_langs {
            let mut checked = selected.contains(lang);
            if ui
                .checkbox(&mut checked, format!("{} ({lang})", LanguageCodes::name(lang)))
                .changed()
            {
                changed = true;
                if checked {
                    if !selected.contains(lang) {
                        selected.push(lang.clone());
                    }
                } else {
                    selected.retain(|x| x != lang);
                }
            }
        }

        if changed {
            if selected.is_empty() {
                self.draft.source_language = "auto".into();
            } else {
                self.draft.source_language = selected.join("+");
            }
        }
    }

    fn ui_correction(&mut self, ui: &mut egui::Ui) {
        ui.heading("OCR Text Correction");
        ui.separator();

        ui.checkbox(
            &mut self.draft.use_hunspell,
            "Enable Hunspell dictionary correction (spellbook)",
        );
        ui.label(format!("Hunspell folder: {}", self.draft.hunspell_path.display()));

        ui.add_space(10.0);
        ui.checkbox(&mut self.draft.use_user_substitutions, "Enable user substitutions");

        ui.add_enabled_ui(self.draft.use_user_substitutions, |ui| {
            ui.horizontal(|ui| {
                ui.label("Lang:");
                ui.add(egui::TextEdit::singleline(&mut self.new_sub_lang).desired_width(60.0));
                ui.label("From:");
                ui.add(egui::TextEdit::singleline(&mut self.new_sub_src).desired_width(110.0));
                ui.label("To:");
                ui.add(egui::TextEdit::singleline(&mut self.new_sub_tgt).desired_width(110.0));
                if ui.button("Add").clicked() && !self.new_sub_src.is_empty() {
                    self.draft.user_substitutions.push(Substitution {
                        language: self.new_sub_lang.trim().to_string(),
                        source: self.new_sub_src.clone(),
                        target: self.new_sub_tgt.clone(),
                    });
                    self.new_sub_src.clear();
                    self.new_sub_tgt.clear();
                }
            });

            ui.add_space(6.0);
            let mut remove_idx = None;
            egui::Grid::new("subs_table").striped(true).num_columns(4).show(ui, |ui| {
                ui.strong("Language");
                ui.strong("Source");
                ui.strong("Target");
                ui.strong("");
                ui.end_row();
                for (i, sub) in self.draft.user_substitutions.iter().enumerate() {
                    ui.label(&sub.language);
                    ui.label(&sub.source);
                    ui.label(&sub.target);
                    if ui.small_button("Delete").clicked() {
                        remove_idx = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove_idx {
                self.draft.user_substitutions.remove(i);
            }
        });
    }

    fn ui_translation(&mut self, ui: &mut egui::Ui) -> Option<SettingsAction> {
        let mut action = None;
        ui.heading("Translation (13 Native Rust API/LLM Services)");
        ui.separator();

        ui.checkbox(&mut self.draft.do_translation, "Enable translation");
        ui.add_enabled_ui(self.draft.do_translation, |ui| {
            ui.horizontal(|ui| {
                ui.label("Target language:");
                egui::ComboBox::from_id_salt("settings_tgt_lang")
                    .selected_text(LanguageCodes::name(&self.draft.target_language))
                    .show_ui(ui, |ui| {
                        for lang in &self.target_langs {
                            ui.selectable_value(
                                &mut self.draft.target_language,
                                lang.clone(),
                                LanguageCodes::name(lang),
                            );
                        }
                    });
                ui.label("Timeout (s):");
                ui.add(
                    egui::DragValue::new(&mut self.draft.translation_timeout_secs).range(3..=120),
                );
            });
            ui.checkbox(&mut self.draft.ignore_ssl_errors, "Ignore SSL certificate errors");

            ui.add_space(8.0);
            ui.strong("Active priority order (fallback from top to bottom):");

            let mut move_up = None;
            let mut move_down = None;
            let mut remove_active = None;
            for (i, id) in self.draft.translators.iter().enumerate() {
                let display = self
                    .provider_metas
                    .iter()
                    .find(|m| m.id == id)
                    .map(|m| m.display_name)
                    .unwrap_or(id.as_str());
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {display}", i + 1));
                    if i > 0 && ui.small_button("Up").clicked() {
                        move_up = Some(i);
                    }
                    if i + 1 < self.draft.translators.len() && ui.small_button("Down").clicked() {
                        move_down = Some(i);
                    }
                    if ui.small_button("Configure").clicked() {
                        self.configuring_provider = Some(id.clone());
                    }
                    if ui.small_button("Disable").clicked() {
                        remove_active = Some(i);
                    }
                });
            }
            if let Some(i) = move_up {
                self.draft.translators.swap(i - 1, i);
            }
            if let Some(i) = move_down {
                self.draft.translators.swap(i, i + 1);
            }
            if let Some(i) = remove_active {
                self.draft.translators.remove(i);
            }

            ui.add_space(8.0);
            ui.strong("All available API / LLM providers:");
            for meta in &self.provider_metas {
                let enabled = self.draft.translators.iter().any(|x| x == meta.id);
                ui.horizontal(|ui| {
                    let mut checked = enabled;
                    if ui.checkbox(&mut checked, meta.display_name).changed() {
                        if checked {
                            self.draft.translators.push(meta.id.to_string());
                        } else {
                            self.draft.translators.retain(|x| x != meta.id);
                        }
                    }
                    if meta.requires_api_key || meta.has_model || meta.has_ollama_host {
                        if ui.small_button("Configure").clicked() {
                            self.configuring_provider = Some(meta.id.to_string());
                        }
                    }
                });
            }

            // Inline configuration panel for selected provider
            if let Some(pid) = self.configuring_provider.clone() {
                if let Some(meta) = self.provider_metas.iter().find(|m| m.id == pid).copied() {
                    ui.add_space(10.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(format!("Configure: {}", meta.display_name));
                            if !meta.key_hint_url.is_empty() {
                                ui.hyperlink_to("Get key / Docs", meta.key_hint_url);
                            }
                        });
                        let cfg = self.draft.provider_configs.entry(pid.clone()).or_default();
                        egui::Grid::new("provider_cfg_grid").num_columns(2).show(ui, |ui| {
                            if meta.requires_api_key {
                                ui.label("API Key:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut cfg.api_key)
                                        .password(true)
                                        .desired_width(320.0),
                                );
                                ui.end_row();
                            }
                            if meta.has_model {
                                ui.label("Model:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut cfg.model).desired_width(320.0),
                                );
                                ui.end_row();
                            }
                            if meta.has_api_url {
                                ui.label("API URL:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut cfg.api_url).desired_width(320.0),
                                );
                                ui.end_row();
                            }
                            if meta.has_ollama_host {
                                ui.label("Ollama Host:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut cfg.ollama_host)
                                        .desired_width(320.0),
                                );
                                ui.end_row();
                            }
                        });

                        ui.horizontal(|ui| {
                            let busy = self.testing_provider.as_deref() == Some(pid.as_str());
                            if ui
                                .add_enabled(!busy, egui::Button::new(if busy { "Testing..." } else { "Test connection" }))
                                .clicked()
                            {
                                self.testing_provider = Some(pid.clone());
                                action = Some(SettingsAction::TestProvider {
                                    provider_id: pid.clone(),
                                    draft_settings: self.draft.clone(),
                                });
                            }
                            if ui.button("Close config").clicked() {
                                self.configuring_provider = None;
                            }
                        });

                        if let Some(res) = self.provider_test_status.get(&pid) {
                            match res {
                                Ok(sample) => {
                                    ui.colored_label(
                                        Color32::from_rgb(40, 170, 80),
                                        format!("OK: \"Hello world\" → \"{sample}\""),
                                    );
                                }
                                Err(e) => {
                                    ui.colored_label(
                                        Color32::from_rgb(220, 60, 60),
                                        format!("Failed: {e}"),
                                    );
                                }
                            }
                        }
                    });
                }
            }
        });
        action
    }

    fn ui_representation(&mut self, ui: &mut egui::Ui) {
        ui.heading("Result Appearance");
        ui.separator();

        ui.horizontal(|ui| {
            ui.radio_value(&mut self.draft.result_show_type, ResultMode::Widget, "Floating Popup");
            ui.radio_value(&mut self.draft.result_show_type, ResultMode::Tooltip, "Tray Notification");
        });

        ui.add_space(6.0);
        ui.checkbox(&mut self.draft.show_captured, "Show captured image in popup");
        ui.checkbox(&mut self.draft.show_recognized, "Show recognized source text");

        ui.horizontal(|ui| {
            ui.label("Font size:");
            ui.add(egui::Slider::new(&mut self.draft.font_size, 8..=24));
        });

        ui.horizontal(|ui| {
            ui.label("Text color:");
            ui.color_edit_button_srgb(&mut self.draft.font_color);
            ui.label("Background color:");
            ui.color_edit_button_srgb(&mut self.draft.background_color);
        });

        ui.add_space(8.0);
        let bg = Color32::from_rgb(
            self.draft.background_color[0],
            self.draft.background_color[1],
            self.draft.background_color[2],
        );
        let fg = Color32::from_rgb(
            self.draft.font_color[0],
            self.draft.font_color[1],
            self.draft.font_color[2],
        );
        egui::Frame::new()
            .fill(bg)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Sample text — Xin chào thế giới! こんにちは")
                        .color(fg)
                        .size(self.draft.font_size as f32),
                );
            });
    }

    fn ui_update(&mut self, ui: &mut egui::Ui) -> Option<SettingsAction> {
        let mut action = None;
        ui.heading("OCR & Hunspell Resource Updates");
        ui.separator();

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.fetching_manifest, egui::Button::new("Check for updates"))
                .clicked()
            {
                self.fetching_manifest = true;
                self.update_status = "Fetching updates.json...".into();
                action = Some(SettingsAction::FetchManifest);
            }
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.update_filter);
        });
        ui.label(&self.update_status);
        ui.separator();

        let filter = self.update_filter.trim().to_ascii_lowercase();
        if let Some(ref manifest) = self.manifest {
            for cat in &manifest.categories {
                egui::CollapsingHeader::new(format!("{} ({})", cat.name, cat.components.len()))
                    .default_open(cat.name == "recognizers")
                    .show(ui, |ui| {
                        for comp in &cat.components {
                            if !filter.is_empty() && !comp.name.to_ascii_lowercase().contains(&filter) {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                ui.label(&comp.name);
                                let state_color = match comp.state {
                                    ComponentState::Actual => Color32::from_rgb(50, 170, 80),
                                    ComponentState::UpdateAvailable => Color32::from_rgb(220, 150, 30),
                                    _ => Color32::GRAY,
                                };
                                ui.colored_label(state_color, comp.state.label());

                                if comp.size > 0 {
                                    ui.label(format!("{:.1} MB", comp.size as f64 / 1_048_576.0));
                                }

                                if let Some(&prog) = self.download_progress.get(&comp.name) {
                                    ui.add(
                                        egui::ProgressBar::new(prog)
                                            .desired_width(110.0)
                                            .show_percentage(),
                                    );
                                } else {
                                    if comp.state != ComponentState::Actual {
                                        if ui.small_button("Install / Update").clicked() {
                                            action = Some(SettingsAction::InstallComponent(comp.clone()));
                                        }
                                    }
                                    if comp.state == ComponentState::Actual
                                        || comp.state == ComponentState::UpdateAvailable
                                    {
                                        if ui.small_button("Remove").clicked() {
                                            action = Some(SettingsAction::RemoveComponent(comp.clone()));
                                        }
                                    }
                                }
                            });
                        }
                    });
            }
        }
        action
    }

    fn ui_help(&self, ui: &mut egui::Ui) {
        ui.heading(format!("ScreenTranslator {} (Rust + egui)", env!("CARGO_PKG_VERSION")));
        ui.separator();
        ui.label("• Runs in the system tray (no main window).");
        ui.label("• Press Capture hotkey (default Ctrl+Alt+Z), drag over text to OCR & translate.");
        ui.label("• Hold Ctrl while dragging to select multiple regions; right-click a region to customize or lock it.");
        ui.label("• On Linux Wayland, bind desktop shortcuts to: screen-translator --capture / --repeat / --locked.");
        ui.add_space(8.0);
        ui.label(format!("Config file: {}", self.draft.config_path().display()));
        ui.label(format!("Tessdata dir: {}", self.draft.tessdata_path.display()));
        ui.label(format!("Hunspell dir: {}", self.draft.hunspell_path.display()));
    }
}
