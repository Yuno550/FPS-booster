//! Storage Sense check: reads Windows Storage Sense registry settings
//! (enabled/disabled, schedule, temporary file cleanup, Recycle Bin and
//! Downloads age thresholds, and Group Policy override) and turns them into
//! a plain-word status card for This PC.
//!
//! Strictly read-only: never changes Windows Storage Sense or deletes files.
//! None of this calls Windows; `platform/windows/storage_sense.rs` reads the
//! registry and passes the raw values here.

/// Raw DWORD values read from Windows' Storage Sense registry keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StorageSenseRaw {
    /// `HKLM\SOFTWARE\Policies\Microsoft\Windows\StorageSense\AllowStorageSenseGlobal`
    /// (1 = forced on by policy, 0 = forced off by policy).
    pub policy_global: Option<u32>,
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy\01`
    /// (1 = on, 0 = off).
    pub enabled: Option<u32>,
    /// Value `2048`: cadence in days (0 = during low free disk space, 1 = daily,
    /// 7 = weekly, 30 = monthly).
    pub cadence_days: Option<u32>,
    /// Value `04`: clean temporary files (1 = on, 0 = off).
    pub clean_temp: Option<u32>,
    /// Value `08`: delete Recycle Bin files automatically (1 = on, 0 = off).
    pub clean_recycle: Option<u32>,
    /// Value `256`: Recycle Bin age threshold in days (0 = never).
    pub recycle_days: Option<u32>,
    /// Value `32`: delete Downloads folder files automatically (1 = on, 0 = off).
    pub clean_downloads: Option<u32>,
    /// Value `512`: Downloads age threshold in days (0 = never).
    pub downloads_days: Option<u32>,
    /// Non-empty if the registry read failed unexpectedly.
    pub read_error: Option<String>,
}

/// Plain-word Storage Sense status card for This PC.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct StorageSenseCard {
    /// `"on"`, `"off"`, or `"unknown"`.
    pub state: String,
    /// True when Windows Group Policy forces Storage Sense on or off.
    pub managed_by_policy: bool,
    /// Short plain-word status line.
    pub summary: String,
    /// When Storage Sense runs (e.g. "During low free disk space", "Every week").
    pub schedule: Option<String>,
    /// Recycle Bin cleanup rule, when known.
    pub recycle_bin: Option<String>,
    /// Downloads folder cleanup rule, when known.
    pub downloads: Option<String>,
    /// Whether automatic temp-file cleanup is turned on, when known.
    pub temp_files: Option<bool>,
    /// Plain-word tip explaining what Storage Sense does and where to change it.
    pub tip: String,
    /// Error message when Windows didn't let us read the registry.
    pub error: Option<String>,
}

const TIP_ON: &str = "Windows automatically frees up space by clearing old temporary files. To adjust it, open Windows Settings > System > Storage > Storage Sense. TweakHawk never changes this setting.";
const TIP_OFF: &str = "Storage Sense is off, so Windows won't clear old temporary files on its own. If your drive fills up, you can turn it on in Windows Settings > System > Storage > Storage Sense. TweakHawk never changes this setting.";
const TIP_UNKNOWN: &str = "Windows didn't report a saved Storage Sense state yet (it may still be at its default). Check Windows Settings > System > Storage > Storage Sense. TweakHawk never changes this setting.";
const TIP_POLICY: &str = "This PC's Storage Sense setting is managed by a Windows policy. TweakHawk never changes policy settings.";

fn schedule_text(cadence: Option<u32>) -> Option<String> {
    match cadence? {
        0 => Some("During low free disk space".into()),
        1 => Some("Every day".into()),
        7 => Some("Every week".into()),
        30 => Some("Every month".into()),
        n => Some(format!("Every {n} days")),
    }
}

fn folder_threshold(enabled_flag: Option<u32>, days: Option<u32>) -> Option<String> {
    if enabled_flag == Some(0) {
        return Some("Off".into());
    }
    match days {
        Some(0) => Some("Never".into()),
        Some(1) => Some("After 1 day".into()),
        Some(n) => Some(format!("After {n} days")),
        None => match enabled_flag {
            Some(1) => Some("On".into()),
            _ => None,
        },
    }
}

/// Converts raw Windows Storage Sense registry readings into a plain-word card.
pub fn interpret(raw: &StorageSenseRaw) -> StorageSenseCard {
    // Group Policy overrides the user key; a user-key read error must not hide
    // a valid policy read, and user-key schedule/thresholds are not shown when
    // policy manages Storage Sense.
    if let Some(policy @ (0 | 1)) = raw.policy_global {
        let on = policy == 1;
        return StorageSenseCard {
            state: if on { "on".into() } else { "off".into() },
            managed_by_policy: true,
            summary: if on { "On (managed by policy)".into() } else { "Off (managed by policy)".into() },
            schedule: None,
            recycle_bin: None,
            downloads: None,
            temp_files: None,
            tip: TIP_POLICY.into(),
            error: None,
        };
    }

    if let Some(err) = &raw.read_error {
        return StorageSenseCard {
            state: "unknown".into(),
            managed_by_policy: false,
            summary: "Couldn't verify".into(),
            schedule: None,
            recycle_bin: None,
            downloads: None,
            temp_files: None,
            tip: TIP_UNKNOWN.into(),
            error: Some(err.clone()),
        };
    }

    let schedule = schedule_text(raw.cadence_days);
    let recycle_bin = folder_threshold(raw.clean_recycle, raw.recycle_days);
    let downloads = folder_threshold(raw.clean_downloads, raw.downloads_days);
    let temp_files = match raw.clean_temp {
        Some(1) => Some(true),
        Some(0) => Some(false),
        _ => None,
    };

    match raw.enabled {
        Some(1) => {
            let summary = match &schedule {
                Some(s) => format!("On ({})", s.to_ascii_lowercase()),
                None => "On".into(),
            };
            StorageSenseCard {
                state: "on".into(),
                managed_by_policy: false,
                summary,
                schedule,
                recycle_bin,
                downloads,
                temp_files,
                tip: TIP_ON.into(),
                error: None,
            }
        }
        Some(0) => StorageSenseCard {
            state: "off".into(),
            managed_by_policy: false,
            summary: "Off".into(),
            schedule: None,
            recycle_bin: None,
            downloads: None,
            temp_files: None,
            tip: TIP_OFF.into(),
            error: None,
        },
        _ => StorageSenseCard {
            state: "unknown".into(),
            managed_by_policy: false,
            summary: "Couldn't verify".into(),
            schedule: None,
            recycle_bin: None,
            downloads: None,
            temp_files: None,
            tip: TIP_UNKNOWN.into(),
            error: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_with_schedule_and_thresholds() {
        let raw = StorageSenseRaw {
            enabled: Some(1),
            cadence_days: Some(7),
            clean_temp: Some(1),
            clean_recycle: Some(1),
            recycle_days: Some(30),
            clean_downloads: Some(1),
            downloads_days: Some(0),
            ..StorageSenseRaw::default()
        };
        let card = interpret(&raw);
        assert_eq!(card.state, "on");
        assert!(!card.managed_by_policy);
        assert_eq!(card.summary, "On (every week)");
        assert_eq!(card.schedule.as_deref(), Some("Every week"));
        assert_eq!(card.recycle_bin.as_deref(), Some("After 30 days"));
        assert_eq!(card.downloads.as_deref(), Some("Never"));
        assert_eq!(card.temp_files, Some(true));
        assert!(card.tip.contains("never changes this setting"));
        assert_eq!(card.error, None);
    }

    #[test]
    fn enabled_low_space_and_daily_monthly_custom() {
        for (days, expected) in [
            (0, "During low free disk space"),
            (1, "Every day"),
            (30, "Every month"),
            (14, "Every 14 days"),
        ] {
            let card = interpret(&StorageSenseRaw {
                enabled: Some(1),
                cadence_days: Some(days),
                ..StorageSenseRaw::default()
            });
            assert_eq!(card.schedule.as_deref(), Some(expected));
        }
    }

    #[test]
    fn disabled_and_policy_override() {
        let off = interpret(&StorageSenseRaw {
            enabled: Some(0),
            cadence_days: Some(7),
            ..StorageSenseRaw::default()
        });
        assert_eq!(off.state, "off");
        assert_eq!(off.summary, "Off");
        assert_eq!(off.schedule, None);

        let forced_off = interpret(&StorageSenseRaw {
            policy_global: Some(0),
            enabled: Some(1),
            cadence_days: Some(1),
            ..StorageSenseRaw::default()
        });
        assert_eq!(forced_off.state, "off");
        assert!(forced_off.managed_by_policy);
        assert_eq!(forced_off.summary, "Off (managed by policy)");

        let forced_on = interpret(&StorageSenseRaw {
            policy_global: Some(1),
            enabled: Some(0),
            cadence_days: Some(0),
            ..StorageSenseRaw::default()
        });
        assert_eq!(forced_on.state, "on");
        assert!(forced_on.managed_by_policy);
        assert_eq!(forced_on.summary, "On (managed by policy)");
        assert_eq!(forced_on.schedule, None);
        assert_eq!(forced_on.recycle_bin, None);
        assert_eq!(forced_on.downloads, None);
        assert_eq!(forced_on.temp_files, None);
    }

    #[test]
    fn policy_on_hides_user_schedule_and_survives_user_read_error() {
        let card = interpret(&StorageSenseRaw {
            policy_global: Some(1),
            enabled: Some(1),
            cadence_days: Some(7),
            clean_temp: Some(1),
            clean_recycle: Some(1),
            recycle_days: Some(30),
            clean_downloads: Some(1),
            downloads_days: Some(14),
            read_error: None,
        });
        assert_eq!(card.state, "on");
        assert!(card.managed_by_policy);
        assert_eq!(card.summary, "On (managed by policy)");
        assert_eq!(card.schedule, None);
        assert_eq!(card.recycle_bin, None);
        assert_eq!(card.downloads, None);
        assert_eq!(card.temp_files, None);
        assert_eq!(card.error, None);

        let with_user_err = interpret(&StorageSenseRaw {
            policy_global: Some(1),
            read_error: Some("Access denied".into()),
            ..StorageSenseRaw::default()
        });
        assert_eq!(with_user_err.state, "on");
        assert!(with_user_err.managed_by_policy);
        assert_eq!(with_user_err.summary, "On (managed by policy)");
        assert_eq!(with_user_err.error, None);

        let off_with_user_err = interpret(&StorageSenseRaw {
            policy_global: Some(0),
            read_error: Some("Access denied".into()),
            ..StorageSenseRaw::default()
        });
        assert_eq!(off_with_user_err.state, "off");
        assert!(off_with_user_err.managed_by_policy);
        assert_eq!(off_with_user_err.summary, "Off (managed by policy)");
        assert_eq!(off_with_user_err.error, None);
    }

    #[test]
    fn missing_or_error_is_honest_unknown() {
        let missing = interpret(&StorageSenseRaw::default());
        assert_eq!(missing.state, "unknown");
        assert_eq!(missing.summary, "Couldn't verify");
        assert_eq!(missing.error, None);

        let err = interpret(&StorageSenseRaw {
            read_error: Some("Access denied".into()),
            ..StorageSenseRaw::default()
        });
        assert_eq!(err.state, "unknown");
        assert_eq!(err.error.as_deref(), Some("Access denied"));
    }

    #[test]
    fn folder_disabled_flag_shows_off() {
        let card = interpret(&StorageSenseRaw {
            enabled: Some(1),
            clean_recycle: Some(0),
            recycle_days: Some(30),
            clean_downloads: Some(1),
            downloads_days: Some(1),
            ..StorageSenseRaw::default()
        });
        assert_eq!(card.recycle_bin.as_deref(), Some("Off"));
        assert_eq!(card.downloads.as_deref(), Some("After 1 day"));
    }
}
