// Runs before the app compiles. Tauri uses it to read tauri.conf.json,
// the icons and the permission files.

/// Every command in main.rs's generate_handler!. Listing them here makes
/// each one need a permission, so a window can call only what its file in
/// capabilities/ allows: the main window all of them, the game strip only
/// live_stats. A command missing here can't be called at all, and
/// tests/capabilities-test.mjs checks the three lists match.
const COMMANDS: &[&str] = &[
    "app_mode",
    "run_scan",
    "apply_fixes",
    "make_restore_point",
    "undo_all",
    "bg_apps_read",
    "bg_apps_set",
    "bg_apps_undo",
    "bg_apps_cost",
    "look_read",
    "look_set",
    "look_undo",
    "set_game_mode",
    "game_mode_is_on",
    "live_stats",
    "storage_drives",
    "storage_scan",
    "storage_status",
    "storage_cancel",
    "storage_view",
    "storage_closer",
    "storage_open",
    "system_vitals",
    "top_processes",
    "ssd_health",
    "battery_info",
    "recent_crashes",
    "wake_info",
    "storage_sense_info",
    "game_health_check",
    "old_installers",
    "recycle_installers",
    "open_installer",
    "usb_ports",
    "apply_preset",
    "undo_preset",
    "revert_changes",
    "save_known_good",
    "forget_known_good",
    "own_usage",
    "driver_panel",
    "driver_set",
    "driver_put_back",
    "change_history",
    "export_recovery",
    "running_games",
    "use_graphics_card",
    "presentmon_status",
    "open_tools_folder",
    "open_settings_page",
    "fps_test",
    "gpu_choices",
    "remove_gpu_choice",
    "set_compat_flags",
    "compat_choices",
    "remove_compat_choice",
    "startup_check",
    "start_with_windows_status",
    "set_start_with_windows",
    "set_close_to_tray",
    "set_game_strip",
    "started_in_tray",
    "check_for_update",
    "install_update",
];

fn main() {
    // The DLLs TweakHawk.exe loads as it starts (pdh, powrprof, cfgmgr32 and
    // the rest) come only from the app's own folder and System32, never from
    // the folder it was started in or PATH, where another program could put
    // a look-alike. The installer puts the app in Program Files.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x1000");
    }
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)))
        .expect("failed to read tauri.conf.json, the icons or the permission files");
}