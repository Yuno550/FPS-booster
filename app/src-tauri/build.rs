// Runs before the app compiles. Tauri uses it to read tauri.conf.json,
// the icons and the permission files.
fn main() {
    // The DLLs FrameForge.exe loads as it starts (pdh, powrprof, cfgmgr32 and
    // the rest) come only from the app's own folder and System32, never from
    // the folder it was started in or PATH, where another program could put
    // a look-alike. The installer puts the app in Program Files.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x1000");
    }
    tauri_build::build()
}
