//! Game overlays: reads Steam's own per-account settings file
//! (`userdata\<account>\config\localconfig.vdf`) for its overlay switch,
//! Medal's own settings files under your app data folders, and Xbox Game
//! Bar's `AppCaptureEnabled` (your account) and `AllowGameDVR` (machine
//! policy) registry values, opened for reading only.
//! core/src/overlays.rs says what it means; the other overlays come from
//! the process list the scan already takes.
//!
//! Only reads. Never opens a game's or launcher's program files, never
//! follows a link or junction, never reads a file bigger than
//! `MAX_CONFIG_BYTES`, and never writes, blocks or renames anything.

use std::io::Read;
use std::path::{Path, PathBuf};

use frameforge_core::library;
use frameforge_core::model::OverlayFiles;
use frameforge_core::overlays::{MAX_CONFIG_BYTES, MAX_STEAM_ACCOUNTS};

use super::{files, registry as reg};

/// One Steam settings file's text, or why it wasn't read.
fn read_config(path: &Path) -> Result<String, String> {
    // The file and the folders that lead to it inside userdata.
    read_capped(path, 4, "Steam's settings file is too big to read")
}

/// One small text file, or why it wasn't read. `depth` is how many of the
/// file and its parent folders must not be links: a link could point
/// anywhere, so it's never followed.
fn read_capped(path: &Path, depth: usize, too_big: &str) -> Result<String, String> {
    if path.ancestors().take(depth).any(files::is_link) {
        return Err("it's a link, so TweakHawk didn't follow it".into());
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| "it couldn't be opened".to_string())?;
    if !meta.is_file() {
        return Err("it isn't a plain file".into());
    }
    if meta.len() > MAX_CONFIG_BYTES as u64 {
        return Err(too_big.into());
    }
    let file = std::fs::File::open(path).map_err(|_| "it couldn't be opened".to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| "it couldn't be read".to_string())?;
    if bytes.len() > MAX_CONFIG_BYTES {
        return Err(too_big.into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_string())?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

/// Steam account folders are numbers.
fn is_account(name: &str) -> bool {
    !name.is_empty() && name.len() <= 20 && name.chars().all(|c| c.is_ascii_digit())
}

/// Everything the overlay check reads: Steam's and Medal's own settings
/// files and Xbox Game Bar's switches. Only reads.
pub fn read() -> OverlayFiles {
    let mut out = steam();
    out.medal_configs = medal();
    gamebar(&mut out);
    out
}

/// At most this many Medal settings files are read from each folder.
const MAX_MEDAL_FILES: usize = 4;

/// A Medal file worth reading: a JSON file named for settings or config.
fn is_medal_settings(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.len() <= 64 && n.ends_with(".json") && (n.contains("settings") || n.contains("config"))
}

/// Medal's settings files right inside `Medal` under your Roaming and Local
/// app data folders (asked of Windows itself, not read from %APPDATA%).
/// Never follows a link, never reads more than `MAX_CONFIG_BYTES` a file,
/// and never writes. Empty when Medal's folders aren't there.
fn medal() -> Vec<Result<String, String>> {
    use super::sys::{known_folder, FOLDERID_LOCAL_APP_DATA, FOLDERID_ROAMING_APP_DATA};
    let mut out = Vec::new();
    for base in [&FOLDERID_ROAMING_APP_DATA, &FOLDERID_LOCAL_APP_DATA] {
        let Some(base) = known_folder(base) else { continue };
        out.extend(medal_in(&base.join("Medal")));
    }
    out
}

/// The settings files in one Medal folder.
fn medal_in(dir: &Path) -> Vec<Result<String, String>> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(_) => return vec![Err("Medal's folder couldn't be opened".into())],
        Ok(_) if files::is_link(dir) => return vec![Err("Medal's folder is a link, so TweakHawk didn't follow it".into())],
        Ok(m) if !m.is_dir() => return Vec::new(),
        Ok(_) => {}
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return vec![Err("Medal's folder couldn't be read".into())],
    };
    let mut names: Vec<std::ffi::OsString> =
        entries.flatten().map(|e| e.file_name()).filter(|n| is_medal_settings(&n.to_string_lossy())).collect();
    names.sort();
    names
        .into_iter()
        .take(MAX_MEDAL_FILES)
        .map(|n| read_capped(&dir.join(n), 2, "Medal's settings file is too big to read"))
        .collect()
}

/// Xbox Game Bar's switches: your own `AppCaptureEnabled` and the
/// machine-wide `AllowGameDVR` policy. Both opened for reading only.
fn gamebar(out: &mut OverlayFiles) {
    use frameforge_core::paths::{GAMEDVR, GAMEDVR_POLICY_MACHINE};
    out.gamebar_capture = reg::read_u32(GAMEDVR, "AppCaptureEnabled");
    out.gamebar_policy = reg::read_u32(GAMEDVR_POLICY_MACHINE, "AllowGameDVR");
    out.gamebar_error =
        reg::read_error(GAMEDVR, "AppCaptureEnabled").or_else(|| reg::read_error(GAMEDVR_POLICY_MACHINE, "AllowGameDVR"));
}

/// Steam's overlay settings files, from the folder Steam itself saved in
/// the registry. Empty when Steam isn't installed.
fn steam() -> OverlayFiles {
    let Some(root) = reg::read_text(r"HKCU:\Software\Valve\Steam", "SteamPath") else {
        return OverlayFiles::default();
    };
    let root = root.trim().replace('/', "\\");
    if library::drive_of(&root).is_none() || root.chars().count() > library::MAX_PATH_CHARS || root.chars().any(char::is_control) {
        return OverlayFiles::default();
    }
    let root = PathBuf::from(root);
    let userdata = root.join("userdata");
    // An uninstalled Steam can leave SteamPath behind: only count Steam as
    // installed when its program or its userdata folder is there.
    let here = |p: &PathBuf| std::fs::symlink_metadata(p).is_ok();
    if !here(&root.join("steam.exe")) && !here(&userdata) {
        return OverlayFiles::default();
    }
    let mut out = OverlayFiles { steam_installed: true, ..Default::default() };
    if files::is_link(&userdata) {
        out.steam_configs.push(Err("Steam's userdata folder is a link, so TweakHawk didn't follow it".into()));
        return out;
    }
    let entries = match std::fs::read_dir(&userdata) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
        Err(e) => {
            out.steam_configs.push(Err(format!("Steam's userdata folder couldn't be read ({e})")));
            return out;
        }
    };
    // One past the cap, so the core can say not every account was read.
    let accounts = entries
        .flatten()
        .filter(|e| is_account(&e.file_name().to_string_lossy()))
        .take(MAX_STEAM_ACCOUNTS + 1);
    for account in accounts {
        let path = account.path().join("config").join("localconfig.vdf");
        // An account that never saved settings has no file: nothing to say.
        // Any other error (access denied) is read below and says why.
        if let Err(e) = std::fs::symlink_metadata(&path) {
            if e.kind() == std::io::ErrorKind::NotFound {
                continue;
            }
        }
        out.steam_configs.push(read_config(&path));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tweakhawk-overlay-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        dir
    }

    #[test]
    fn reads_a_small_settings_file() {
        let dir = temp_dir("small");
        let path = dir.join("config").join("localconfig.vdf");
        std::fs::write(&path, "\u{feff}\"UserLocalConfigStore\" { \"EnableGameOverlay\" \"1\" }").unwrap();
        let text = read_config(&path).unwrap();
        assert!(text.starts_with("\"UserLocalConfigStore\""));
        assert_eq!(frameforge_core::overlays::steam_flag(&text), Ok(Some(true)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_big_missing_and_non_text_files() {
        let dir = temp_dir("refuse");
        let path = dir.join("config").join("localconfig.vdf");
        assert!(read_config(&path).is_err(), "missing");
        std::fs::write(&path, vec![b' '; MAX_CONFIG_BYTES + 1]).unwrap();
        assert_eq!(read_config(&path), Err("Steam's settings file is too big to read".into()));
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0xd8]).unwrap();
        assert_eq!(read_config(&path), Err("it isn't text".into()));
        assert!(read_config(&dir.join("config")).is_err(), "a folder isn't a file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn medal_reads_only_small_settings_files_in_its_folder() {
        let dir = temp_dir("medal");
        assert!(medal_in(&dir.join("missing")).is_empty(), "no Medal folder: nothing to say");
        std::fs::write(dir.join("settings.json"), "\u{feff}{\"overlayEnabled\": false}").unwrap();
        std::fs::write(dir.join("log.txt"), "not read").unwrap();
        std::fs::write(dir.join("cache.json"), "not read").unwrap();
        let read = medal_in(&dir);
        assert_eq!(read.len(), 1, "{read:?}");
        let text = read[0].clone().unwrap();
        assert_eq!(frameforge_core::overlays::medal_flag(&text), Ok(Some(false)));
        std::fs::write(dir.join("user-config.json"), vec![b' '; MAX_CONFIG_BYTES + 1]).unwrap();
        let read = medal_in(&dir);
        assert!(read.contains(&Err("Medal's settings file is too big to read".into())), "{read:?}");
        // A file, not a folder, named Medal: nothing to read.
        assert!(medal_in(&dir.join("log.txt")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn medal_settings_names() {
        assert!(is_medal_settings("settings.json"));
        assert!(is_medal_settings("UserConfig.JSON"));
        assert!(!is_medal_settings("settings.json.bak"));
        assert!(!is_medal_settings("clips.json"));
        assert!(!is_medal_settings(&format!("{}settings.json", "x".repeat(60))));
    }

    #[test]
    fn account_folders_are_numbers() {
        assert!(is_account("12345678"));
        assert!(!is_account("ac_cache"));
        assert!(!is_account(""));
        assert!(!is_account("..\\..\\x"));
    }
}
