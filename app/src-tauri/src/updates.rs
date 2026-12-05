//! Auto-update. TweakHawk asks GitHub for `latest.json` only when you press
//! Check now, or once a day at start when "Check for updates" is on in
//! Settings. Nothing about your PC is sent. A newer version is shown with
//! its notes, and nothing downloads until you press Update now. Tauri's
//! updater then downloads the new installer, refuses it unless its signature
//! matches the public key in `updater.pub`, and runs it. The installer
//! closes TweakHawk and opens the new version.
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
}

pub use imp::{check, install};
