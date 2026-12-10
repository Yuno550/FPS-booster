//! Game overlays: reads Steam's own per-account settings file
//! (`userdata\<account>\config\localconfig.vdf`) for its overlay switch.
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

/// One settings file's text, or why it wasn't read.
fn read_config(path: &Path) -> Result<String, String> {
    // The file and the folders that lead to it inside userdata. A link could
    // point anywhere, so it's never followed.
    if path.ancestors().take(4).any(files::is_link) {
        return Err("it's a link, so TweakHawk didn't follow it".into());
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| "it couldn't be opened".to_string())?;
    if !meta.is_file() {
        return Err("it isn't a plain file".into());
    }
    if meta.len() > MAX_CONFIG_BYTES as u64 {
        return Err("Steam's settings file is too big to read".into());
    }
    let file = std::fs::File::open(path).map_err(|_| "it couldn't be opened".to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| "it couldn't be read".to_string())?;
    if bytes.len() > MAX_CONFIG_BYTES {
        return Err("Steam's settings file is too big to read".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_string())?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

/// Steam account folders are numbers.
fn is_account(name: &str) -> bool {
    !name.is_empty() && name.len() <= 20 && name.chars().all(|c| c.is_ascii_digit())
}

/// Steam's overlay settings files, from the folder Steam itself saved in
/// the registry. Empty when Steam isn't installed.
pub fn read() -> OverlayFiles {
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
    let mut out = OverlayFiles { steam_installed: true, steam_configs: Vec::new() };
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
    fn account_folders_are_numbers() {
        assert!(is_account("12345678"));
        assert!(!is_account("ac_cache"));
        assert!(!is_account(""));
        assert!(!is_account("..\\..\\x"));
    }
}
