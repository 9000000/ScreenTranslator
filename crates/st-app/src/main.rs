#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod ui;

use app::ScreenTranslatorApp;
use eframe::egui;
use st_platform::{IpcCommand, SingleInstance};
use tracing_subscriber::EnvFilter;

fn parse_cli_command() -> Option<IpcCommand> {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--version" | "-v" => {
                println!("ScreenTranslator {} (Rust)", env!("CARGO_PKG_VERSION"));
                if let Some(ver) = st_ocr::ffi::tesseract_version() {
                    println!("Tesseract: {ver}");
                }
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("ScreenTranslator {} (Rust)", env!("CARGO_PKG_VERSION"));
                println!("Usage: screen-translator [OPTIONS]");
                println!("  --capture   Trigger screen capture on running instance");
                println!("  --repeat    Repeat last capture");
                println!("  --locked    Capture saved (locked) areas");
                println!("  --settings  Open settings window");
                println!("  --version   Print version information");
                std::process::exit(0);
            }
            "--capture" => return Some(IpcCommand::Capture),
            "--repeat" => return Some(IpcCommand::RepeatCapture),
            "--locked" => return Some(IpcCommand::CaptureLocked),
            "--settings" => return Some(IpcCommand::Settings),
            "--quit" => return Some(IpcCommand::Quit),
            _ => {}
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let initial_cmd = parse_cli_command();
    let Some(single_instance) = SingleInstance::acquire_or_send(initial_cmd) else {
        // Another instance is already running (and received our IPC command if any)
        return Ok(());
    };

    // Keep the 1x1 root viewport on-screen at (0, 0) with 100% transparency (alpha=0)
    // and mouse passthrough so it is completely invisible & non-interactive, while Windows
    // ALWAYS delivers WM_PAINT immediately (note: -32000 is Windows' minimized sentinel!).
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ScreenTranslator")
            .with_inner_size([1.0, 1.0])
            .with_position([0.0, 0.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_mouse_passthrough(true)
            .with_visible(true)
            .with_taskbar(false),
        ..Default::default()
    };

    eframe::run_native(
        "ScreenTranslator",
        options,
        Box::new(move |cc| {
            fonts::install_base_unicode_font(&cc.egui_ctx);
            Ok(Box::new(ScreenTranslatorApp::new(
                cc.egui_ctx.clone(),
                single_instance,
                initial_cmd,
            )))
        }),
    )
}
