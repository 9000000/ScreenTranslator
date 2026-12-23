use crate::fonts;
use crate::ui::overlay::{CaptureArea, OverlayAction, OverlayState};
use crate::ui::result_popup::{ResultAction, ResultEditorState, ResultPopupState};
use crate::ui::settings_window::{SettingsAction, SettingsWindowState};
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui;
use st_core::{Generation, Point, Settings, SettingsValidator, Task};
use st_correct::Corrector;
use st_ocr::{OcrHandle, TesseractEngine};
#[cfg(not(target_os = "windows"))]
use st_platform::capture_all_monitors;
use st_platform::{
    HotkeyAction, HotkeyManager, IpcCommand, ScreenSnapshot, SingleInstance, TrayAction,
    TrayIconState, TrayManager, autostart, clipboard, memory, win32_input,
};
#[cfg(target_os = "windows")]
use st_platform::win32_overlay::{
    self, NativeArea, NativeCapturedRegion, NativeOverlayOutcome, VirtualDesktopSnapshot,
};
use st_translate::{TranslationService, provider_requires_api_key};
use st_updater::{
    DEFAULT_UPDATES_URL, Installer, UpdateManifest, default_expansions, download_with_fallback,
    fetch_manifest,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tracing::{error, info, warn};

const ICON_IDLE: &[u8] = include_bytes!("../../../share/images/STIconBlue.png");
const ICON_BUSY: &[u8] = include_bytes!("../../../share/images/STIconOrange.png");
const ICON_SUCCESS: &[u8] = include_bytes!("../../../share/images/STIconGreen.png");
const ICON_ERROR: &[u8] = include_bytes!("../../../share/images/STIconRed.png");

const SNAPSHOT_TTL_SECS: u64 = 60;

pub enum BackgroundEvent {
    TaskCompleted(Task),
    #[cfg(target_os = "windows")]
    NativeOverlayFinished(Result<NativeOverlayOutcome, String>),
    ManifestFetched(Result<UpdateManifest, String>),
    DownloadProgress {
        component: String,
        progress: f32,
    },
    ComponentInstalled {
        component: String,
        result: Result<(), String>,
    },
    ProviderTested {
        provider_id: String,
        result: Result<String, String>,
    },
}

pub struct ScreenTranslatorApp {
    ctx: egui::Context,
    runtime: Arc<Runtime>,
    settings: Settings,

    single_instance: SingleInstance,
    tray: TrayManager,
    hotkeys: HotkeyManager,

    ocr: Arc<OcrHandle>,
    corrector: Arc<Mutex<Corrector>>,
    translator: Arc<TranslationService>,

    bg_tx: Sender<BackgroundEvent>,
    bg_rx: Receiver<BackgroundEvent>,
    has_active_timers: Arc<AtomicBool>,

    // Runtime state
    generation: Generation,
    active_tasks: usize,
    fatal_error: Option<String>,
    temporal_icon_until: Option<Instant>,
    status_toast: Option<(String, bool, Instant)>,
    last_snapshot: Option<(ScreenSnapshot, Instant)>,
    locked_areas: Vec<CaptureArea>,
    #[cfg(target_os = "windows")]
    native_overlay_active: bool,
    #[cfg(target_os = "windows")]
    last_win32_snapshot: Option<(VirtualDesktopSnapshot, Instant)>,
    #[cfg(target_os = "windows")]
    native_locked_areas: Vec<NativeArea>,
    was_busy_ui: bool,

    // Sub-windows
    overlay: Option<OverlayState>,
    result_popups: Vec<ResultPopupState>,
    last_tasks: Vec<Task>,
    result_editor: Option<ResultEditorState>,
    settings_window: Option<SettingsWindowState>,
    should_quit: bool,
}

impl ScreenTranslatorApp {
    pub fn new(
        ctx: egui::Context,
        single_instance: SingleInstance,
        initial_cmd: Option<IpcCommand>,
    ) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(1)
                .build()
                .expect("tokio runtime"),
        );

        let mut settings = Settings::load();
        // Auto-detect portable assets/tessdata next to executable if default path is empty
        if TesseractEngine::available_language_ids(&settings.tessdata_path).is_empty() {
            let local_assets = Settings::exe_dir().join("assets");
            let local_tess = local_assets.join("tessdata");
            if !TesseractEngine::available_language_ids(&local_tess).is_empty() {
                settings.tessdata_path = local_tess;
                settings.hunspell_path = local_assets.join("hunspell");
            }
        }
        settings.run_at_system_start = autostart::is_run_at_startup_enabled();

        // Lazily load CJK font only if target language is already CJK/Korean
        fonts::ensure_cjk_fonts_if_needed(&ctx, "", &settings.target_language);

        let ocr = Arc::new(OcrHandle::spawn(settings.tessdata_path.clone()));
        let corrector = Arc::new(Mutex::new(Corrector::new(settings.hunspell_path.clone())));
        let translator = Arc::new(TranslationService::new());

        let tray = TrayManager::new(ICON_IDLE, ICON_BUSY, ICON_SUCCESS, ICON_ERROR);
        {
            let wake_tray_ctx = ctx.clone();
            tray.set_wake_callback(Arc::new(move || {
                wake_tray_ctx.request_repaint_of(egui::ViewportId::ROOT);
                wake_tray_ctx.request_repaint();
            }));
        }
        let hotkeys = HotkeyManager::new();

        let (bg_tx, bg_rx) = unbounded();
        let has_active_timers = Arc::new(AtomicBool::new(false));

        // Event-driven wakeup thread: ONLY calls ctx.request_repaint() when real
        // tray/hotkey/IPC/background events arrive or a short UI timer is active.
        // Consumes ~0% CPU and 0 GPU frames while idle!
        let wake_ctx = ctx.clone();
        let ipc_pending = single_instance.pending_flag();
        let bg_rx_watcher = bg_rx.clone();
        let timers_flag = has_active_timers.clone();
        std::thread::Builder::new()
            .name("st-event-watcher".into())
            .spawn(move || {
                let mut idle_ticks = 0u32;
                loop {
                    std::thread::sleep(Duration::from_millis(40));
                    let has_event = st_platform::has_pending_platform_events()
                        || ipc_pending.load(Ordering::Acquire)
                        || !bg_rx_watcher.is_empty();

                    if has_event {
                        idle_ticks = 0;
                        wake_ctx.request_repaint_of(egui::ViewportId::ROOT);
                        wake_ctx.request_repaint();
                    } else if timers_flag.load(Ordering::Relaxed) {
                        // Tick only ~2x/sec for toast expiration / snapshot TTL
                        idle_ticks += 1;
                        if idle_ticks >= 12 {
                            idle_ticks = 0;
                            wake_ctx.request_repaint_of(egui::ViewportId::ROOT);
                        }
                    } else {
                        idle_ticks = 0;
                    }
                }
            })
            .ok();

        let mut app = Self {
            ctx,
            runtime,
            settings,
            single_instance,
            tray,
            hotkeys,
            ocr,
            corrector,
            translator,
            bg_tx,
            bg_rx,
            has_active_timers,
            generation: 0,
            active_tasks: 0,
            fatal_error: None,
            temporal_icon_until: None,
            status_toast: None,
            last_snapshot: None,
            locked_areas: Vec::new(),
            #[cfg(target_os = "windows")]
            native_overlay_active: false,
            #[cfg(target_os = "windows")]
            last_win32_snapshot: None,
            #[cfg(target_os = "windows")]
            native_locked_areas: Vec::new(),
            was_busy_ui: false,
            overlay: None,
            result_popups: Vec::new(),
            last_tasks: Vec::new(),
            result_editor: None,
            settings_window: None,
            should_quit: false,
        };

        app.apply_runtime_settings();

        // Only auto-open Settings if no OCR languages are installed anywhere
        let installed = TesseractEngine::available_language_ids(&app.settings.tessdata_path);
        if installed.is_empty() {
            app.open_settings();
        } else {
            if let Some(cmd) = initial_cmd {
                app.handle_ipc(cmd);
            } else {
                // Trim startup working set immediately when starting quietly in tray
                memory::trim_working_set();
            }
        }

        app
    }

    fn apply_runtime_settings(&mut self) {
        self.fatal_error = None;
        self.ocr.reset(self.settings.tessdata_path.clone());
        if let Ok(mut c) = self.corrector.lock() {
            c.reset(self.settings.hunspell_path.clone());
        }
        fonts::ensure_cjk_fonts_if_needed(&self.ctx, "", &self.settings.target_language);

        let failed_hotkeys = self.hotkeys.update_from_settings(&self.settings);
        if !failed_hotkeys.is_empty() {
            self.show_toast(
                format!(
                    "Failed to register global hotkeys: {}",
                    failed_hotkeys.join(", ")
                ),
                true,
            );
        }

        let installed = TesseractEngine::available_language_ids(&self.settings.tessdata_path);
        let avail_translators = self.translator.provider_ids();
        SettingsValidator::correct(&mut self.settings, &installed, &avail_translators);
        let errors = SettingsValidator::check(
            &self.settings,
            &installed,
            &avail_translators,
            provider_requires_api_key,
        );
        if !errors.is_empty() {
            self.fatal_error = Some(errors[0].message());
        }
        self.update_tray_state();
    }

    fn sync_ui_timers_and_memory(&mut self) {
        let now = Instant::now();

        // Expire raw screenshot snapshot after SNAPSHOT_TTL_SECS when overlay is closed
        if self.overlay.is_none() {
            if let Some((_, ts)) = &self.last_snapshot {
                if now.duration_since(*ts).as_secs() >= SNAPSHOT_TTL_SECS {
                    self.last_snapshot = None;
                    self.update_tray_state();
                    memory::trim_working_set();
                }
            }
            #[cfg(target_os = "windows")]
            if !self.native_overlay_active {
                if let Some((_, ts)) = &self.last_win32_snapshot {
                    if now.duration_since(*ts).as_secs() >= SNAPSHOT_TTL_SECS {
                        self.last_win32_snapshot = None;
                        self.update_tray_state();
                        memory::trim_working_set();
                    }
                }
            }
        }

        let ui_open = self.overlay.is_some()
            || !self.result_popups.is_empty()
            || self.result_editor.is_some()
            || self.settings_window.is_some();

        // Whenever transitioning from active UI back to completely idle tray, trim working set
        if self.was_busy_ui && !ui_open && self.active_tasks == 0 {
            memory::trim_working_set();
        }
        self.was_busy_ui = ui_open;

        #[cfg(target_os = "windows")]
        let has_win_snap = self.last_win32_snapshot.is_some();
        #[cfg(not(target_os = "windows"))]
        let has_win_snap = false;

        let needs_timer = self.temporal_icon_until.is_some()
            || self.status_toast.is_some()
            || self.last_snapshot.is_some()
            || has_win_snap;
        self.has_active_timers
            .store(needs_timer, Ordering::Relaxed);
    }

    fn update_tray_state(&mut self) {
        #[cfg(target_os = "windows")]
        let native_active = self.native_overlay_active;
        #[cfg(not(target_os = "windows"))]
        let native_active = false;

        let blocked = self.overlay.is_some() || native_active || self.settings_window.is_some();
        self.hotkeys.set_blocked(blocked);
        // Enable temporary global Escape ONLY while egui overlay or result popup is open
        // (native Win32 GDI overlay handles WM_KEYDOWN VK_ESCAPE directly!)
        let esc_needed = self.overlay.is_some() || !self.result_popups.is_empty();
        self.hotkeys.set_cancel_hotkey_enabled(esc_needed);

        // Watch for outside mouse clicks while result popups are shown (and editor isn't open)
        win32_input::set_watching_popups(!self.result_popups.is_empty() && self.result_editor.is_none());

        #[cfg(target_os = "windows")]
        let (can_repeat, can_locked) = (
            self.last_win32_snapshot.is_some(),
            !self.native_locked_areas.is_empty(),
        );
        #[cfg(not(target_os = "windows"))]
        let (can_repeat, can_locked) = (
            self.last_snapshot.is_some(),
            !self.locked_areas.is_empty(),
        );

        self.tray.set_enabled_states(
            blocked,
            can_repeat,
            can_locked,
            !self.last_tasks.is_empty(),
        );

        if let Some(until) = self.temporal_icon_until {
            if Instant::now() < until {
                return;
            }
            self.temporal_icon_until = None;
        }

        if let Some(ref err) = self.fatal_error {
            self.tray
                .set_state(TrayIconState::Error, &format!("ScreenTranslator — {err}"));
        } else if self.active_tasks > 0 {
            self.tray
                .set_state(TrayIconState::Busy, "ScreenTranslator — Processing...");
        } else {
            self.tray.set_state(TrayIconState::Idle, "ScreenTranslator");
        }
    }

    fn show_toast(&mut self, msg: String, is_error: bool) {
        if is_error {
            warn!("{msg}");
            self.tray
                .set_state(TrayIconState::Error, &format!("ScreenTranslator — {msg}"));
        } else {
            info!("{msg}");
        }
        self.temporal_icon_until = Some(Instant::now() + Duration::from_secs(3));
        self.status_toast = Some((msg, is_error, Instant::now() + Duration::from_secs(4)));
        self.has_active_timers.store(true, Ordering::Relaxed);
    }

    fn start_capture(&mut self, reuse_last_snapshot: bool) {
        #[cfg(target_os = "windows")]
        {
            if self.native_overlay_active {
                return;
            }
            let had_popups = !self.result_popups.is_empty();
            self.result_popups.clear();
            let existing = if reuse_last_snapshot {
                match self.last_win32_snapshot.as_ref() {
                    Some((s, _)) => Some(s.clone()),
                    None => return,
                }
            } else {
                if had_popups {
                    std::thread::sleep(Duration::from_millis(60));
                }
                None
            };

            self.native_overlay_active = true;
            self.update_tray_state();

            let locked = self.native_locked_areas.clone();
            let src_lang = self.settings.source_language.clone();
            let tgt_lang = self.settings.target_language.clone();
            let use_hunspell = self.settings.use_hunspell;
            let tx = self.bg_tx.clone();
            let ctx = self.ctx.clone();

            std::thread::Builder::new()
                .name("st-win32-overlay".into())
                .spawn(move || {
                    let res = win32_overlay::run_capture_overlay(
                        existing,
                        locked,
                        src_lang,
                        tgt_lang,
                        use_hunspell,
                    );
                    let _ = tx.send(BackgroundEvent::NativeOverlayFinished(res));
                    ctx.request_repaint();
                })
                .ok();
            return;
        }

        #[cfg(not(target_os = "windows"))]
        {
            // Guard against re-entry / key repeat while overlay is already active
            if self.overlay.is_some() {
                return;
            }

            let had_popups = !self.result_popups.is_empty();
            self.result_popups.clear();

            let snapshot = if reuse_last_snapshot {
                match self.last_snapshot.as_ref() {
                    Some((s, _)) => s.clone(),
                    None => return,
                }
            } else {
                // Only wait briefly if a visible popup needed time to disappear
                if had_popups {
                    std::thread::sleep(Duration::from_millis(60));
                }
                match capture_all_monitors() {
                    Ok(s) => {
                        self.last_snapshot = Some((s.clone(), Instant::now()));
                        s
                    }
                    Err(e) => {
                        self.show_toast(format!("Screen capture failed: {e}"), true);
                        return;
                    }
                }
            };

            let installed = TesseractEngine::available_language_ids(&self.settings.tessdata_path);
            self.overlay = Some(OverlayState::new(
                snapshot,
                self.locked_areas.clone(),
                &self.settings,
                installed,
            ));
            self.update_tray_state();
            self.ctx.request_repaint();
        }
    }

    fn capture_locked(&mut self) {
        #[cfg(target_os = "windows")]
        {
            if self.native_locked_areas.is_empty() || self.native_overlay_active {
                return;
            }
            let had_popups = !self.result_popups.is_empty();
            self.result_popups.clear();
            if had_popups {
                std::thread::sleep(Duration::from_millis(60));
            }
            let snap = match win32_overlay::capture_virtual_desktop() {
                Ok(s) => {
                    self.last_win32_snapshot = Some((s.clone(), Instant::now()));
                    s
                }
                Err(e) => {
                    self.show_toast(format!("Screen capture failed: {e}"), true);
                    return;
                }
            };
            let mut regions = Vec::new();
            for area in &self.native_locked_areas {
                if let Some(img) = win32_overlay::crop_snapshot_rgba(&snap, area.local_rect) {
                    regions.push(NativeCapturedRegion {
                        global_origin: Point::new(
                            snap.bounds.x + area.local_rect.x,
                            snap.bounds.y + area.local_rect.y,
                        ),
                        image: Arc::new(img),
                        source_language: area.source_language.clone(),
                        target_language: area.target_language.clone(),
                        use_hunspell: area.use_hunspell,
                    });
                }
            }
            self.submit_native_regions(regions);
            return;
        }

        #[cfg(not(target_os = "windows"))]
        {
            if self.locked_areas.is_empty() || self.overlay.is_some() {
                return;
            }
            let had_popups = !self.result_popups.is_empty();
            self.result_popups.clear();
            if had_popups {
                std::thread::sleep(Duration::from_millis(60));
            }
            let snapshot = match capture_all_monitors() {
                Ok(s) => {
                    self.last_snapshot = Some((s.clone(), Instant::now()));
                    s
                }
                Err(e) => {
                    self.show_toast(format!("Screen capture failed: {e}"), true);
                    return;
                }
            };
            let areas = self.locked_areas.clone();
            self.submit_areas(&snapshot, &areas);
        }
    }

    #[cfg(target_os = "windows")]
    fn submit_native_regions(&mut self, regions: Vec<NativeCapturedRegion>) {
        if regions.is_empty() {
            return;
        }
        self.generation += 1;
        let gen = self.generation;
        self.last_tasks.clear();
        self.result_popups.clear();

        for reg in regions {
            let task = Task {
                generation: gen,
                capture_point: reg.global_origin,
                captured: Some(reg.image),
                use_hunspell: reg.use_hunspell,
                source_language: reg.source_language,
                target_language: if self.settings.do_translation {
                    reg.target_language
                } else {
                    String::new()
                },
                translators: self.settings.translators.clone(),
                ..Default::default()
            };
            self.spawn_pipeline(task, 96.0, true);
        }
        self.update_tray_state();
    }

    fn submit_areas(&mut self, snapshot: &ScreenSnapshot, areas: &[CaptureArea]) {
        if areas.is_empty() {
            return;
        }
        self.generation += 1;
        let gen = self.generation;
        self.last_tasks.clear();
        self.result_popups.clear();

        for area in areas {
            let Some(cropped) = snapshot.crop_monitor(area.monitor_idx, area.local_rect) else {
                continue;
            };
            let mon = &snapshot.monitors[area.monitor_idx];
            let global_point = Point::new(
                mon.rect.x + area.local_rect.x,
                mon.rect.y + area.local_rect.y,
            );
            let dpi = 96.0 * (mon.scale_factor as f64).max(1.0);

            let task = Task {
                generation: gen,
                capture_point: global_point,
                captured: Some(Arc::new(cropped)),
                use_hunspell: area.use_hunspell,
                source_language: area.source_language.clone(),
                target_language: if self.settings.do_translation {
                    area.target_language.clone()
                } else {
                    String::new()
                },
                translators: self.settings.translators.clone(),
                ..Default::default()
            };
            self.spawn_pipeline(task, dpi, true);
        }
        self.update_tray_state();
    }

    fn spawn_pipeline(&mut self, task: Task, dpi: f64, run_ocr: bool) {
        self.active_tasks += 1;
        let ocr = self.ocr.clone();
        let corrector = self.corrector.clone();
        let translator = self.translator.clone();
        let settings = self.settings.clone();
        let tx = self.bg_tx.clone();
        let ctx = self.ctx.clone();

        self.runtime.spawn(async move {
            let mut t = task;
            if run_ocr {
                t = tokio::task::spawn_blocking(move || ocr.recognize(t, dpi))
                    .await
                    .unwrap_or_else(|e| {
                        let mut failed = Task::default();
                        failed.error = format!("OCR task panicked: {e}");
                        failed
                    });
                if t.is_valid() {
                    let s_clone = settings.clone();
                    let c_clone = corrector.clone();
                    t = tokio::task::spawn_blocking(move || {
                        if let Ok(mut guard) = c_clone.lock() {
                            guard.correct_task(t, &s_clone)
                        } else {
                            t
                        }
                    })
                    .await
                    .unwrap_or_default();
                }
            }
            if t.is_valid() && !t.target_language.is_empty() {
                t = translator.translate_task(t, &settings).await;
            }
            let _ = tx.send(BackgroundEvent::TaskCompleted(t));
            ctx.request_repaint();
        });
    }

    fn open_settings(&mut self) {
        if self.settings_window.is_some() {
            return;
        }
        let installed = TesseractEngine::available_language_ids(&self.settings.tessdata_path);
        self.settings_window = Some(SettingsWindowState::new(
            self.settings.clone(),
            installed,
            self.translator.provider_metas(),
        ));
        self.update_tray_state();
    }

    fn copy_task_to_clipboard(&mut self, task: &Task) {
        let mut text = task.corrected.clone();
        if !task.translated.is_empty() {
            if !text.is_empty() {
                text.push_str(" - ");
            }
            text.push_str(&task.translated);
        }
        match clipboard::copy_text(&text) {
            Ok(()) => self.show_toast("Copied to clipboard".into(), false),
            Err(e) => self.show_toast(e, true),
        }
    }

    fn handle_ipc(&mut self, cmd: IpcCommand) {
        match cmd {
            IpcCommand::Capture => self.start_capture(false),
            IpcCommand::RepeatCapture => self.start_capture(true),
            IpcCommand::CaptureLocked => self.capture_locked(),
            IpcCommand::ShowLast => self.show_last_results(),
            IpcCommand::Clipboard => {
                if let Some(first) = self.last_tasks.first().cloned() {
                    self.copy_task_to_clipboard(&first);
                }
            }
            IpcCommand::Settings => self.open_settings(),
            IpcCommand::Quit => self.should_quit = true,
        }
    }

    fn show_last_results(&mut self) {
        if self.last_tasks.is_empty() {
            return;
        }
        self.result_popups = self
            .last_tasks
            .iter()
            .enumerate()
            .map(|(i, t)| ResultPopupState::new(i, t.clone()))
            .collect();
        self.update_tray_state();
    }

    fn handle_global_cancel(&mut self) {
        if let Some(ref mut overlay) = self.overlay {
            if overlay.handle_escape() {
                self.locked_areas = overlay.locked_areas();
                self.overlay = None;
                self.update_tray_state();
            }
            return;
        }
        if !self.result_popups.is_empty() {
            self.result_popups.clear();
            self.update_tray_state();
        }
    }

    fn poll_external_events(&mut self) {
        for act in self.tray.poll_actions() {
            match act {
                TrayAction::Capture => self.start_capture(false),
                TrayAction::RepeatCapture => self.start_capture(true),
                TrayAction::CaptureLocked => self.capture_locked(),
                TrayAction::ShowLast => self.show_last_results(),
                TrayAction::ToClipboard => {
                    if let Some(first) = self.last_tasks.first().cloned() {
                        self.copy_task_to_clipboard(&first);
                    }
                }
                TrayAction::Settings => self.open_settings(),
                TrayAction::Quit => self.should_quit = true,
            }
        }

        for hk in self.hotkeys.poll_events() {
            match hk {
                HotkeyAction::Capture => self.start_capture(false),
                HotkeyAction::RepeatCapture => self.start_capture(true),
                HotkeyAction::ShowLast => self.show_last_results(),
                HotkeyAction::Clipboard => {
                    if let Some(first) = self.last_tasks.first().cloned() {
                        self.copy_task_to_clipboard(&first);
                    }
                }
                HotkeyAction::CaptureLocked => self.capture_locked(),
                HotkeyAction::Cancel => self.handle_global_cancel(),
            }
        }

        for cmd in self.single_instance.poll_commands() {
            self.handle_ipc(cmd);
        }

        while let Ok(ev) = self.bg_rx.try_recv() {
            match ev {
                #[cfg(target_os = "windows")]
                BackgroundEvent::NativeOverlayFinished(res) => {
                    self.native_overlay_active = false;
                    match res {
                        Ok(NativeOverlayOutcome::Cancelled {
                            locked_areas,
                            snapshot,
                        }) => {
                            self.native_locked_areas = locked_areas;
                            self.last_win32_snapshot = Some((snapshot, Instant::now()));
                            self.update_tray_state();
                            memory::trim_working_set();
                        }
                        Ok(NativeOverlayOutcome::Selected {
                            regions,
                            locked_areas,
                            snapshot,
                        }) => {
                            self.native_locked_areas = locked_areas;
                            self.last_win32_snapshot = Some((snapshot, Instant::now()));
                            self.submit_native_regions(regions);
                        }
                        Err(e) => {
                            self.show_toast(format!("Screen capture failed: {e}"), true);
                            self.update_tray_state();
                        }
                    }
                }
                BackgroundEvent::TaskCompleted(task) => {
                    self.active_tasks = self.active_tasks.saturating_sub(1);
                    if !task.is_valid() {
                        self.show_toast(task.error.clone(), true);
                    } else {
                        fonts::ensure_cjk_fonts_if_needed(
                            &self.ctx,
                            &task.corrected,
                            task.effective_source_language(),
                        );
                        fonts::ensure_cjk_fonts_if_needed(
                            &self.ctx,
                            &task.translated,
                            &task.target_language,
                        );
                        self.tray.set_state(TrayIconState::Success, "ScreenTranslator — Done");
                        self.temporal_icon_until = Some(Instant::now() + Duration::from_secs(3));
                        self.last_tasks.push(task.clone());
                        let idx = self.result_popups.len();
                        self.result_popups.push(ResultPopupState::new(idx, task));
                    }
                    self.update_tray_state();
                }
                BackgroundEvent::ManifestFetched(res) => {
                    if let Some(ref mut sw) = self.settings_window {
                        sw.on_manifest_fetched(res);
                    }
                }
                BackgroundEvent::DownloadProgress {
                    component,
                    progress,
                } => {
                    if let Some(ref mut sw) = self.settings_window {
                        sw.set_download_progress(&component, progress);
                    }
                }
                BackgroundEvent::ComponentInstalled { component, result } => {
                    let installed =
                        TesseractEngine::available_language_ids(&self.settings.tessdata_path);
                    if let Some(ref mut sw) = self.settings_window {
                        sw.on_component_installed(&component, result, installed);
                    }
                    self.apply_runtime_settings();
                }
                BackgroundEvent::ProviderTested {
                    provider_id,
                    result,
                } => {
                    if let Some(ref mut sw) = self.settings_window {
                        sw.on_provider_tested(&provider_id, result);
                    }
                }
            }
        }
    }

    fn spawn_manifest_fetch(&self) {
        let settings = self.settings.clone();
        let tx = self.bg_tx.clone();
        let ctx = self.ctx.clone();
        self.runtime.spawn(async move {
            let res = match TranslationService::build_client(&settings) {
                Ok(client) => {
                    let exp = default_expansions(&settings);
                    fetch_manifest(&client, DEFAULT_UPDATES_URL, &exp, env!("CARGO_PKG_VERSION"))
                        .await
                }
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(BackgroundEvent::ManifestFetched(res));
            ctx.request_repaint();
        });
    }

    fn spawn_install_component(&self, comp: st_updater::UpdateComponent) {
        let settings = self.settings.clone();
        let tx = self.bg_tx.clone();
        let ctx = self.ctx.clone();
        let comp_name = comp.name.clone();

        self.runtime.spawn(async move {
            let allowed = vec![
                settings.tessdata_path.clone(),
                settings.hunspell_path.clone(),
                settings.app_dir.clone(),
            ];
            let installer = Installer::new(allowed);
            let client = match TranslationService::build_client(&settings) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(BackgroundEvent::ComponentInstalled {
                        component: comp_name,
                        result: Err(e.to_string()),
                    });
                    ctx.request_repaint();
                    return;
                }
            };

            let total_files = comp.files.len().max(1) as f32;
            let mut err_msg = None;
            for (idx, file) in comp.files.iter().enumerate() {
                let tx_p = tx.clone();
                let ctx_p = ctx.clone();
                let cname = comp_name.clone();
                match download_with_fallback(&client, &file.urls, move |dl, total| {
                    let frac = if total > 0 {
                        (dl as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    let overall = (idx as f32 + frac) / total_files;
                    let _ = tx_p.send(BackgroundEvent::DownloadProgress {
                        component: cname.clone(),
                        progress: overall,
                    });
                    ctx_p.request_repaint();
                })
                .await
                {
                    Ok(bytes) => {
                        if let Err(e) = installer.install_bytes(&file.expanded_path, &bytes) {
                            err_msg = Some(e.to_string());
                            break;
                        }
                    }
                    Err(e) => {
                        err_msg = Some(e);
                        break;
                    }
                }
            }

            let _ = tx.send(BackgroundEvent::ComponentInstalled {
                component: comp_name,
                result: match err_msg {
                    None => Ok(()),
                    Some(e) => Err(e),
                },
            });
            ctx.request_repaint();
        });
    }

    fn spawn_provider_test(&self, provider_id: String, draft_settings: Settings) {
        let translator = self.translator.clone();
        let tx = self.bg_tx.clone();
        let ctx = self.ctx.clone();
        self.runtime.spawn(async move {
            let res = translator
                .test_provider(&provider_id, &draft_settings)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BackgroundEvent::ProviderTested {
                provider_id,
                result: res,
            });
            ctx.request_repaint();
        });
    }
}

impl eframe::App for ScreenTranslatorApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_external_events();

        if self.should_quit {
            self.hotkeys.set_cancel_hotkey_enabled(false);
            self.hotkeys.set_blocked(true);
            win32_input::set_watching_popups(false);
            self.tray.destroy();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            std::process::exit(0);
        }

        // Refresh tray icon once temporal status expires
        if let Some(until) = self.temporal_icon_until {
            if Instant::now() >= until {
                self.temporal_icon_until = None;
                self.update_tray_state();
            }
        }

        // 1. Capture Overlay Viewports (one fullscreen borderless viewport per monitor)
        if let Some(mut overlay) = self.overlay.take() {
            match overlay.show(ctx) {
                OverlayAction::Continue => {
                    self.overlay = Some(overlay);
                }
                OverlayAction::Cancel => {
                    self.locked_areas = overlay.locked_areas();
                    self.update_tray_state();
                }
                OverlayAction::Process(areas) => {
                    self.locked_areas = overlay.locked_areas();
                    let snapshot = overlay.snapshot.clone();
                    self.submit_areas(&snapshot, &areas);
                }
            }
        }

        // 2. Result Popup Viewports
        let mut actions = Vec::new();
        for popup in &mut self.result_popups {
            if let Some(act) = popup.show(ctx, &self.settings) {
                actions.push(act);
            }
        }
        // Close result popups immediately if the user clicks anywhere outside them
        if !self.result_popups.is_empty() && self.result_editor.is_none() {
            let any_menu_open = self.result_popups.iter().any(|p| p.is_context_menu_open());
            if !any_menu_open {
                let rects: Vec<st_core::Rect> =
                    self.result_popups.iter().map(|p| p.outer_rect_px()).collect();
                if win32_input::poll_click_outside(&rects) {
                    actions.push(ResultAction::HideAll);
                }
            }
        }
        for act in actions {
            match act {
                ResultAction::HideAll => {
                    self.result_popups.clear();
                    self.update_tray_state();
                }
                ResultAction::CopyText(task) => self.copy_task_to_clipboard(&task),
                ResultAction::CopyImage(img) => match clipboard::copy_image(&img) {
                    Ok(()) => self.show_toast("Image copied to clipboard".into(), false),
                    Err(e) => self.show_toast(e, true),
                },
                ResultAction::Edit(task) => {
                    let installed =
                        TesseractEngine::available_language_ids(&self.settings.tessdata_path);
                    self.result_editor = Some(ResultEditorState::new(task, installed));
                }
                ResultAction::NewCapture => self.start_capture(false),
                ResultAction::RepeatCapture => self.start_capture(true),
            }
        }

        // 3. Result Editor Viewport
        if let Some(mut editor) = self.result_editor.take() {
            match editor.show(ctx) {
                Some(Ok(retranslate_task)) => {
                    self.spawn_pipeline(retranslate_task, 96.0, false);
                }
                Some(Err(())) => {}
                None => {
                    self.result_editor = Some(editor);
                }
            }
        }

        // 4. Settings Viewport
        if let Some(mut sw) = self.settings_window.take() {
            match sw.show(ctx) {
                SettingsAction::None => {
                    self.settings_window = Some(sw);
                }
                SettingsAction::Cancel => {
                    self.update_tray_state();
                }
                SettingsAction::Save(new_settings) => {
                    let autostart_changed =
                        new_settings.run_at_system_start != self.settings.run_at_system_start;
                    self.settings = new_settings;
                    self.settings.refresh_paths();
                    if let Err(e) = self.settings.save() {
                        error!("Failed to save settings: {e}");
                        self.show_toast(format!("Failed to save settings: {e}"), true);
                    }
                    if autostart_changed {
                        let _ = autostart::set_run_at_startup(self.settings.run_at_system_start);
                    }
                    self.apply_runtime_settings();
                }
                SettingsAction::FetchManifest => {
                    self.spawn_manifest_fetch();
                    self.settings_window = Some(sw);
                }
                SettingsAction::InstallComponent(comp) => {
                    self.spawn_install_component(comp);
                    self.settings_window = Some(sw);
                }
                SettingsAction::RemoveComponent(comp) => {
                    let allowed = vec![
                        self.settings.tessdata_path.clone(),
                        self.settings.hunspell_path.clone(),
                    ];
                    let installer = Installer::new(allowed);
                    for f in &comp.files {
                        let _ = installer.remove_file(&f.expanded_path);
                    }
                    let installed =
                        TesseractEngine::available_language_ids(&self.settings.tessdata_path);
                    sw.on_component_installed(&comp.name, Ok(()), installed);
                    self.apply_runtime_settings();
                    self.settings_window = Some(sw);
                }
                SettingsAction::TestProvider {
                    provider_id,
                    draft_settings,
                } => {
                    self.spawn_provider_test(provider_id, draft_settings);
                    self.settings_window = Some(sw);
                }
            }
        }

        // 5. Floating Status Toast (brief error/info feedback)
        if let Some((msg, is_err, until)) = self.status_toast.clone() {
            if Instant::now() < until {
                ctx.show_viewport_immediate(
                    egui::ViewportId::from_hash_of("st_toast"),
                    egui::ViewportBuilder::default()
                        .with_title("Notification")
                        .with_decorations(false)
                        .with_always_on_top()
                        .with_taskbar(false)
                        .with_inner_size([360.0, 56.0])
                        .with_position([24.0, 24.0]),
                    |ctx, _class| {
                        let fill = if is_err {
                            egui::Color32::from_rgb(160, 35, 35)
                        } else {
                            egui::Color32::from_rgb(35, 95, 60)
                        };
                        egui::CentralPanel::default()
                            .frame(egui::Frame::new().fill(fill).inner_margin(10.0))
                            .show(ctx, |ui| {
                                ui.colored_label(egui::Color32::WHITE, &msg);
                            });
                    },
                );
            } else {
                self.status_toast = None;
            }
        }

        self.sync_ui_timers_and_memory();
    }
}
