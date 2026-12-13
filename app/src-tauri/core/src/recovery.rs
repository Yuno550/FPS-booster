//! The recovery kit: a folder you can keep, with what you need to put your
//! settings back even if TweakHawk won't open. Settings > Safety >
//! Export recovery kit writes it to `Documents\TweakHawk recovery`:
//!
//! - backup.json : a checked copy of your originals. Only entries that pass
//!   Undo's own checks AND are a place TweakHawk changes (one of the fixes,
//!   a startup app's switch, a game's graphics choice or compatibility
//!   flags, TweakHawk's own Start with Windows line) are copied. Anything else, such as an entry
//!   another program planted, is left out and counted.
//! - fps-booster.ps1 : the script, as built into this copy of TweakHawk.
//! - Undo-TweakHawk.cmd : a fixed file that starts the script's -Undo.
//! - READ ME.txt : what it does and what it can't do.
//!
//! No code is made from your settings. The .cmd is the same text for
//! everyone, the backup is JSON data that the script reads with
//! ConvertFrom-Json and checks again entry by entry, and nothing from it is
//! ever run. The copy holds no PC name.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::backup::{Backup, UndoStep};

/// What Export recovery kit made, for the note in Settings.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct RecoveryReport {
    /// Where it is, without your user name: `Documents\TweakHawk recovery`.
    pub folder: String,
    /// Saved settings copied into it.
    pub kept: usize,
    /// Entries left out because they didn't pass the checks.
    pub skipped: usize,
    /// True when TweakHawk has GPU driver settings saved, which the kit
    /// can't put back.
    pub gpu_saved: bool,
}

/// The kit's folder name inside Documents.
pub const FOLDER: &str = "TweakHawk recovery";

/// True when the kit folder, as Windows resolves it on disk, is exactly
/// `FOLDER` inside your Documents folder, also as resolved. Documents may
/// live anywhere (OneDrive, another drive); the kit must not lead out of it
/// through a link or junction. Both paths come from `canonicalize`, so they
/// may start with `\\?\`.
pub fn kit_folder_ok(docs_real: &str, kit_real: &str) -> bool {
    fn plain(p: &str) -> String {
        let p = p.strip_prefix(r"\\?\UNC\").map(|rest| format!(r"\\{rest}")).unwrap_or_else(|| p.strip_prefix(r"\\?\").unwrap_or(p).to_string());
        p.trim_end_matches('\\').to_lowercase()
    }
    let docs = plain(docs_real);
    !docs.is_empty() && plain(kit_real) == format!("{docs}\\{}", FOLDER.to_lowercase())
}

/// Starts the script's Undo. If your live backup is still there, it uses
/// that one (so TweakHawk and the kit never disagree), and otherwise the
/// copy next to it. PowerShell by its full path, so a powershell.exe on
/// PATH or in this folder never runs instead.
pub const UNDO_CMD: &str = "@echo off\r
rem TweakHawk recovery kit: puts back the settings TweakHawk or fps-booster.ps1 changed.\r
rem This file is the same for everyone. It never changes and holds none of your settings.\r
setlocal\r
set \"PS=%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\"\r
set \"KIT=%~dp0\"\r
if exist \"%LOCALAPPDATA%\\FpsBooster\\backup.json\" (\r
  echo Using your current backup in %%LOCALAPPDATA%%\\FpsBooster.\r
  \"%PS%\" -NoProfile -ExecutionPolicy Bypass -File \"%KIT%fps-booster.ps1\" -Undo\r
) else (\r
  echo Using the copy of your backup in this folder.\r
  \"%PS%\" -NoProfile -ExecutionPolicy Bypass -File \"%KIT%fps-booster.ps1\" -Undo -BackupPath \"%KIT%backup.json\"\r
)\r
echo.\r
pause\r
";

/// Next to the backup: when everything in it was last put back (a full
/// Undo, or the last setting put back one by one).
pub const UNDONE_FILE: &str = "undone.json";

/// undone.json's text. `at` is UTC, like `2026-12-05T10:00:00Z`.
pub fn undone_json(at: &str) -> String {
    format!("{{\n  \"Undone\": \"{at}\"\n}}\n")
}

/// True when a kit copy saved at `kit_saved` was already put back by a full
/// Undo at `undone`, so using it again would put older values over what
/// you changed since. Both as seconds since 1970 (UTC). A kit made after
/// that Undo is a newer backup and is used as normal. The script has the
/// same rule (Test-KitUsedUp).
pub fn kit_used_up(kit_saved: Option<i64>, undone: Option<i64>) -> bool {
    matches!((kit_saved, undone), (Some(k), Some(u)) if k <= u)
}

/// A copy of the backup that holds only entries Undo may write, with no PC
/// name, and how many were left out.
pub fn checked_backup(b: &Backup) -> (Backup, usize) {
    let mut out = Backup::new("");
    out.saved = b.saved.clone();
    let mut skipped = 0;
    let fixes: Vec<String> = crate::runs::fix_entries(b).into_iter().flat_map(|(_, ids)| ids).collect();
    let known = |id: &str, path: &str, name: &str| fixes.iter().any(|f| f.eq_ignore_ascii_case(id)) || known_place(path, name);
    for (e, step) in b.entries.iter().zip(b.undo_steps()) {
        let ok = match &step {
            UndoStep::SetRegistry { id, path, name, data } => known(id, path, name) && crate::parse::undo_may_write_value(path, name, Some(data)),
            UndoStep::DeleteRegistry { id, path, name } => known(id, path, name) && crate::parse::undo_may_write_value(path, name, None),
            UndoStep::PowerPlan { .. } | UndoStep::PowerSetting { .. } | UndoStep::EnableTask { .. } | UndoStep::Hibernate { .. } | UndoStep::DeletePlanCopy { .. } => true,
            UndoStep::UsbHubPower { instance, .. } => crate::usb::hub_instance_ok(instance),
            UndoStep::Broken { .. } => false,
        };
        // A second entry for the same setting is never guessed between.
        let twice = b.entries.iter().filter(|o| o.id.eq_ignore_ascii_case(&e.id)).count() > 1;
        if ok && !twice {
            out.entries.push(e.clone());
        } else {
            skipped += 1;
        }
    }
    (out, skipped)
}

/// A place TweakHawk changes that isn't one fix's list: a startup app's
/// on/off switch, a game's graphics choice, TweakHawk's own Run line, or a
/// Chrome or Edge policy the Background apps tab sets.
fn known_place(path: &str, name: &str) -> bool {
    let p = path.trim_end_matches('\\').to_lowercase();
    let approved = ["\\explorer\\startupapproved\\run", "\\explorer\\startupapproved\\run32", "\\explorer\\startupapproved\\startupfolder"];
    let under_windows = p.starts_with(r"hkcu:\software\microsoft\windows\currentversion") || p.starts_with(r"hklm:\software\microsoft\windows\currentversion");
    (under_windows && approved.iter().any(|a| p.ends_with(a)))
        || p == crate::paths::DIRECTX_USER.to_lowercase()
        || p == crate::paths::APPCOMPAT_LAYERS.to_lowercase()
        || (p == crate::startup::RUN_KEY.to_lowercase() && name == crate::startup::RUN_NAME)
        || crate::bgapps::POLICY_PLACES.iter().any(|(_, at, n)| p == at.to_lowercase() && name.eq_ignore_ascii_case(n))
}

/// READ ME.txt, with the day it was made and what went in.
pub fn readme(date: &str, kept: usize, skipped: usize, gpu_saved: bool) -> String {
    let mut t = String::new();
    t.push_str("TweakHawk recovery kit\r\n=======================\r\n\r\n");
    t.push_str(&format!("Made on {date} (UTC). It holds {kept} saved setting(s).\r\n\r\n"));
    t.push_str("To put your Windows settings back to how they were before TweakHawk:\r\n");
    t.push_str("1. Close TweakHawk if it's open.\r\n");
    t.push_str("2. Double-click Undo-TweakHawk.cmd.\r\n");
    t.push_str("   Some settings need administrator rights: if it says so, right-click it and choose Run as administrator.\r\n\r\n");
    t.push_str("It uses your current backup if TweakHawk still has one, and the copy in this folder if not.\r\n");
    t.push_str("Once TweakHawk's Undo all has put everything back, this copy is used up: the .cmd says so and changes nothing,\r\n");
    t.push_str("so it never puts old values over settings you changed since.\r\n");
    t.push_str("If you apply more fixes later, export the kit again so the copy stays up to date.\r\n\r\n");
    t.push_str("What it can't do:\r\n");
    t.push_str("- It can't put back GPU driver settings (presets and the driver panel) or your refresh rate. Open TweakHawk and use Undo all for those.\r\n");
    t.push_str("- It can't bring back files a Clean up deleted.\r\n");
    if gpu_saved {
        t.push_str("- TweakHawk has GPU driver settings saved right now, so use its Undo all for those.\r\n");
    }
    if skipped > 0 {
        t.push_str(&format!(
            "\r\n{skipped} entry(s) in your backup didn't pass TweakHawk's checks (not a setting TweakHawk changes, or damaged), so they were left out of this copy.\r\n"
        ));
    }
    t.push_str("\r\nNothing in this folder runs on its own, and nothing in it goes online.\r\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{BackupValue, Entry, RegData};

    #[test]
    fn the_cmd_is_fixed_and_only_starts_the_undo() {
        let lower = UNDO_CMD.to_lowercase();
        for banned in ["-command", "-encodedcommand", "invoke-expression", "iex ", "start-process", "http", "curl", "reg add", "reg delete", "del ", "rmdir"] {
            assert!(!lower.contains(banned), "{banned}");
        }
        assert_eq!(UNDO_CMD.matches(" -Undo").count(), 2);
        assert!(UNDO_CMD.contains(r"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"), "PowerShell by its full path");
        // Only Windows' own variables and the kit's folder: nothing of yours.
        let mut rest = UNDO_CMD.to_string();
        for v in ["%%LOCALAPPDATA%%", "%SystemRoot%", "%LOCALAPPDATA%", "%~dp0", "%PS%", "%KIT%"] {
            rest = rest.replace(v, "");
        }
        assert!(!rest.contains('%'), "{rest}");
    }

    #[test]
    fn the_kit_folder_must_be_inside_documents() {
        let kit = |d: &str| format!(r"{d}\{FOLDER}");
        // Plain Documents, and Documents that OneDrive moved.
        assert!(kit_folder_ok(r"\\?\C:\Users\Sam\Documents", &kit(r"\\?\C:\Users\Sam\Documents")));
        assert!(kit_folder_ok(r"\\?\C:\Users\Sam\OneDrive\Documents", &kit(r"\\?\C:\Users\Sam\OneDrive\Documents")));
        assert!(kit_folder_ok(r"\\?\D:\Docs\", &kit(r"\\?\d:\docs")), "case and a trailing slash");
        assert!(kit_folder_ok(r"\\?\UNC\server\home\Sam", &kit(r"\\server\home\Sam")), "a network Documents folder");
        // The kit folder is a junction to somewhere else.
        assert!(!kit_folder_ok(r"\\?\C:\Users\Sam\Documents", r"\\?\C:\Windows\System32"));
        assert!(!kit_folder_ok(r"\\?\C:\Users\Sam\Documents", &kit(r"\\?\C:\Users\Sam\Documents\Other")));
        assert!(!kit_folder_ok(r"\\?\C:\Users\Sam\Documents", r"\\?\C:\Users\Sam\Documents"));
        assert!(!kit_folder_ok("", &kit("")));
    }

    #[test]
    fn only_entries_undo_may_write_go_in_the_copy() {
        let mut b = Backup::new("SAM-PC");
        b.saved = "2026-11-30T10:00:00".into();
        b.record_registry(r"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled", Some(&RegData::Dword(0)));
        // A planted entry aimed at a key TweakHawk never changes.
        b.entries.push(Entry {
            id: r"reg|HKCU:\Software\Microsoft\Windows\CurrentVersion\Run|Evil".into(),
            kind_of_entry: "Registry".into(),
            path: Some(r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run".into()),
            name: Some("Evil".into()),
            existed: Some(true),
            kind: Some("String".into()),
            value: Some(BackupValue::Text("cmd /c whatever".into())),
            ..Entry::default()
        });
        // A damaged one.
        b.entries.push(Entry { id: "x".into(), kind_of_entry: "Registry".into(), ..Entry::default() });
        // Places TweakHawk changes outside the fixes' own lists.
        b.record_registry(r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", "Discord", None);
        b.record_registry(crate::paths::DIRECTX_USER, r"C:\Games\g.exe", None);
        b.record_registry(crate::startup::RUN_KEY, crate::startup::RUN_NAME, None);
        b.record_registry(crate::startup::RUN_KEY, "SomeoneElse", None);
        let (copy, skipped) = checked_backup(&b);
        let ids: Vec<&str> = copy.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(copy.entries.len(), 4, "{ids:?}");
        assert!(!ids.iter().any(|i| i.contains("Evil") || i.contains("SomeoneElse")));
        assert_eq!(skipped, 3);
        assert_eq!(copy.computer, "", "no PC name");
        assert_eq!(copy.saved, b.saved);
    }

    #[test]
    fn a_setting_saved_twice_is_left_out() {
        let mut b = Backup::new("");
        b.record_registry(r"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled", Some(&RegData::Dword(0)));
        let dup = b.entries[0].clone();
        b.entries.push(dup);
        let (copy, skipped) = checked_backup(&b);
        assert!(copy.entries.is_empty());
        assert_eq!(skipped, 2);
    }

    #[test]
    fn the_readme_says_what_it_cant_do() {
        let r = readme("2026-11-30", 4, 1, true);
        assert!(r.contains("can't put back GPU driver settings"));
        assert!(r.contains("1 entry(s)"));
        assert!(r.contains("Run as administrator"));
        assert!(!r.to_lowercase().contains("fps gain"));
    }

    #[test]
    fn a_kit_from_before_undo_all_is_used_up() {
        use super::{kit_used_up, undone_json};
        assert!(kit_used_up(Some(100), Some(200)), "made before Undo all");
        assert!(kit_used_up(Some(200), Some(200)), "the same second");
        assert!(!kit_used_up(Some(300), Some(200)), "a newer backup's kit");
        assert!(!kit_used_up(Some(100), None), "no Undo all yet (or the app data is gone)");
        assert!(!kit_used_up(None, Some(200)), "a kit with no time is used as before");
        assert_eq!(undone_json("2026-12-05T10:00:00Z"), "{\n  \"Undone\": \"2026-12-05T10:00:00Z\"\n}\n");
        assert!(super::readme("x", 1, 0, false).contains("used up"));
    }
}
