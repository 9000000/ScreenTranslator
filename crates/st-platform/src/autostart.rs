use auto_launch::AutoLaunchBuilder;

pub fn set_run_at_startup(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.to_string_lossy();
    let auto = AutoLaunchBuilder::new()
        .set_app_name("ScreenTranslator")
        .set_app_path(&exe_str)
        .build()
        .map_err(|e| format!("Auto-launch init failed: {e}"))?;

    if enabled {
        auto.enable().map_err(|e| format!("Failed to enable autostart: {e}"))
    } else if auto.is_enabled().unwrap_or(false) {
        auto.disable().map_err(|e| format!("Failed to disable autostart: {e}"))
    } else {
        Ok(())
    }
}

pub fn is_run_at_startup_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe_str = exe.to_string_lossy();
    AutoLaunchBuilder::new()
        .set_app_name("ScreenTranslator")
        .set_app_path(&exe_str)
        .build()
        .ok()
        .and_then(|a| a.is_enabled().ok())
        .unwrap_or(false)
}
