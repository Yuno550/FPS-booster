// Runs before the app compiles. Tauri uses it to read tauri.conf.json,
// the icons and the permission files.
fn main() {
    tauri_build::build()
}
