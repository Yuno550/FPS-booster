//! Auto-update. TweakHawk asks GitHub for `latest.json` only when you press
//! Check now, or once a day at start when "Check for updates" is on in
//! Settings. Nothing about your PC is sent. A newer version is shown with
//! its notes, and nothing downloads until you press Update now. Tauri's
//! updater then downloads the new installer, refuses it unless its signature
//! matches the public key in `updater.pub`, and runs it. The installer
//! closes TweakHawk and opens the new version. The next start deletes the
//! downloaded installer the updater had to leave in the temp folder.
//!
//! The rules (key, address, versions, notes) live in
//! `frameforge_core::update` and are tested there.

use serde::Serialize;

/// The public key that every update must be signed with. Kept in the repo
/// (it's public), so every build checks the same signature. Empty until the
/// owner makes a key pair; then updates show as "not set up".
#[cfg_attr(not(windows), allow(dead_code))]
const PUBLIC_KEY_FILE: &str = include_str!("../updater.pub");

/// What Check now found.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    /// False when this build has no update key, so it can't update itself.
    pub configured: bool,
    /// This build's version.
    pub current: String,
    /// A newer version, if there is one.
    pub available: Option<UpdateOffer>,
}

/// A newer version, with its date and release notes.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOffer {
    pub version: String,
    /// YYYY-MM-DD, or "" when the file had no date.
    pub date: String,
    pub notes: String,
}

/// How far a download has got, sent as the "update-progress" event.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    /// None when GitHub didn't say how big the file is.
    pub total: Option<u64>,
}

#[cfg(windows)]
mod imp {
    use super::{UpdateCheck, UpdateOffer, UpdateProgress, PUBLIC_KEY_FILE};
    use frameforge_core::update;
    use std::sync::Mutex;
    use std::time::Duration;
    use tauri::{AppHandle, Emitter};
    use tauri_plugin_updater::{Update, UpdaterExt};

    /// The update the last Check now found, so Update now installs exactly
    /// the version you were shown.
    static FOUND: Mutex<Option<Update>> = Mutex::new(None);

    fn updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
        let key = update::public_key(PUBLIC_KEY_FILE).ok_or("Updates aren't set up in this build.")?;
        let url = update::endpoint(option_env!("TWEAKHAWK_UPDATE_URL"));
        let url: tauri::Url = url.parse().map_err(|_| "The update address in this build isn't valid.".to_string())?;
        app.updater_builder()
            .pubkey(key)
            .endpoints(vec![url])
            .map_err(|e| format!("The update address in this build isn't valid ({e})."))?
            .timeout(Duration::from_secs(30))
            // Only a well-formed, strictly newer version counts.
            .version_comparator(|current, remote| update::is_newer(&current.to_string(), &remote.version.to_string()))
            // The installer starts and TweakHawk closes: same tidy-up as a
            // normal close, so the next start doesn't think it crashed.
            .on_before_exit(crate::platform::clean_exit)
            .build()
            .map_err(|e| format!("Couldn't get the updater ready ({e})."))
    }

    pub async fn check(app: AppHandle) -> Result<UpdateCheck, String> {
        let current = app.package_info().version.to_string();
        let Ok(updater) = updater(&app) else {
            return Ok(UpdateCheck { configured: false, current, available: None });
        };
        let found = updater.check().await.map_err(|e| friendly(&e.to_string()))?;
        let available = match &found {
            Some(u) if update::version_ok(&u.version) => Some(UpdateOffer {
                version: u.version.clone(),
                date: u.date.map(|d| d.date().to_string()).unwrap_or_default(),
                notes: update::clean_notes(u.body.as_deref().unwrap_or("")),
            }),
            _ => None,
        };
        *FOUND.lock().map_err(|_| "The updater stopped unexpectedly.")? = if available.is_some() { found } else { None };
        Ok(UpdateCheck { configured: true, current, available })
    }

    pub async fn install(app: AppHandle, version: String, changing: bool) -> Result<(), String> {
        if let Some(why) = update::install_blocked(changing, crate::platform::game_mode_is_on()) {
            return Err(why.into());
        }
        let found = FOUND.lock().map_err(|_| "The updater stopped unexpectedly.")?.clone();
        let Some(found) = found.filter(|u| u.version == version) else {
            return Err("Check for updates again first, then press Update now.".into());
        };
        let mut downloaded: u64 = 0;
        let progress = app.clone();
        found
            .download_and_install(
                move |chunk, total| {
                    downloaded += chunk as u64;
                    let _ = progress.emit("update-progress", UpdateProgress { downloaded, total });
                },
                || {},
            )
            .await
            .map_err(|e| friendly(&e.to_string()))
    }

    /// Deletes the installers that earlier updates left in the temp folder
    /// (see `update::leftover_dir_version`). Only TweakHawk's own updater
    /// folders, only the installer file in each, and the folder only when
    /// that leaves it empty. A file still in use just stays until next time.
    pub fn clean_leftovers(app_name: &str) {
        clean_leftovers_in(&std::env::temp_dir(), app_name);
    }

    pub(super) fn clean_leftovers_in(temp: &std::path::Path, app_name: &str) {
        let Ok(entries) = std::fs::read_dir(temp) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(version) = name.to_str().and_then(|n| update::leftover_dir_version(n, app_name)) else { continue };
            // A real folder only, never a link that points somewhere else.
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() {
                continue;
            }
            let Ok(files) = std::fs::read_dir(entry.path()) else { continue };
            for file in files.flatten() {
                let real_file = file.file_type().is_ok_and(|t| t.is_file());
                if real_file && file.file_name().to_str().is_some_and(|f| update::leftover_file_ok(f, app_name, version)) {
                    let _ = std::fs::remove_file(file.path());
                }
            }
            // Fails, and so keeps the folder, if anything else is in it.
            let _ = std::fs::remove_dir(entry.path());
        }
    }

    /// The updater's errors in plain words. A bad signature is said plainly,
    /// because it means the download was not from TweakHawk's owner.
    fn friendly(e: &str) -> String {
        let lower = e.to_lowercase();
        if lower.contains("signature") {
            "The download's signature didn't match, so it was thrown away and nothing was installed.".into()
        } else if lower.contains("404") || lower.contains("not found") {
            "No published update was found on GitHub.".into()
        } else if lower.contains("timed out") || lower.contains("dns") || lower.contains("connect") || lower.contains("network") {
            "Couldn't reach GitHub. Check your internet connection and try again.".into()
        } else {
            format!("The update didn't work ({e}).")
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::UpdateCheck;
    use tauri::AppHandle;

    pub async fn check(app: AppHandle) -> Result<UpdateCheck, String> {
        Ok(UpdateCheck { configured: false, current: app.package_info().version.to_string(), available: None })
    }

    pub async fn install(_app: AppHandle, _version: String, _changing: bool) -> Result<(), String> {
        Err("Updates only work in the Windows app.".into())
    }

    pub fn clean_leftovers(_app_name: &str) {}
}

pub use imp::{check, clean_leftovers, install};

#[cfg(all(test, windows))]
mod tests {
    use std::fs;

    #[test]
    fn clean_leftovers_deletes_only_old_update_installers() {
        let root = std::env::temp_dir().join(format!("tweakhawk-cleanup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let dir = |name: &str| {
            let p = root.join(name);
            fs::create_dir_all(&p).unwrap();
            p
        };
        // A normal leftover: installer only, so file and folder both go.
        let old = dir("TweakHawk-0.1.0-beta.5-updater-ab12CD");
        fs::write(old.join("TweakHawk-0.1.0-beta.5-installer.exe"), b"x").unwrap();
        // Something else in the folder: the installer goes, the rest and the folder stay.
        let mixed = dir("TweakHawk-0.1.0-beta.5.1-updater-zz9");
        fs::write(mixed.join("TweakHawk-0.1.0-beta.5.1-installer.exe"), b"x").unwrap();
        fs::write(mixed.join("keep.txt"), b"x").unwrap();
        // Not ours: untouched.
        let other = dir("OtherApp-1.0.0-updater-abc");
        fs::write(other.join("OtherApp-1.0.0-installer.exe"), b"x").unwrap();
        let loose = root.join("TweakHawk-0.1.0-beta.5-installer.exe");
        fs::write(&loose, b"x").unwrap();

        super::imp::clean_leftovers_in(&root, "TweakHawk");

        assert!(!old.exists(), "the old leftover folder is gone");
        assert!(!mixed.join("TweakHawk-0.1.0-beta.5.1-installer.exe").exists());
        assert!(mixed.join("keep.txt").exists(), "other files stay");
        assert!(other.join("OtherApp-1.0.0-installer.exe").exists(), "other apps stay");
        assert!(loose.exists(), "loose files in temp stay");
        fs::remove_dir_all(&root).unwrap();
    }
}
