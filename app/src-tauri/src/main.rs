// Hides the extra black console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// A "command" is a Rust function the web UI can call with `invoke("app_mode")`.
/// Right now it only says we are in preview mode.
///
/// Next phase: add a `run_scan` command here. It would start
/// `powershell.exe -NoProfile -ExecutionPolicy Bypass -File fps-booster.ps1 -ScanOnly`
/// (with a new flag that prints JSON), read the output and send it to the UI.
/// Commands only run what we wrote here, so the web page can't run any
/// program it wants. That limit is a big part of what keeps Tauri apps safe.
#[tauri::command]
fn app_mode() -> &'static str {
    "preview"
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_mode])
        .run(tauri::generate_context!())
        .expect("FrameForge failed to start");
}
