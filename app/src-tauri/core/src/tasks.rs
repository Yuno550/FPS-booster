//! Scheduled updaters: other companies' updaters that Task Scheduler starts
//! by itself (when you sign in, every hour, every day). One that starts in
//! the middle of a game can cause a hitch while it checks and downloads.
//!
//! Only listed, never changed: an updater keeps its app safe, and pausing it
//! is the app's own choice. Windows' own tasks (under \Microsoft\) are left
//! out on the Windows side, and only updaters FrameForge knows by name are
//! listed, so no security product or driver task ever shows here.

use crate::model::{Check, Status};

/// The biggest list read, in bytes, and the most lines read.
pub const MAX_LIST_BYTES: usize = 512 * 1024;
pub const MAX_LINES: usize = 2000;

/// One task, from the Windows side's tab-separated list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScheduledTask {
    pub path: String,
    pub name: String,
    /// "Ready", "Running", "Disabled"...
    pub state: String,
    /// The program its first action starts, as written in the task.
    pub exe: String,
    /// What starts it: "Logon", "Daily", "Time", "Boot", "Idle"...
    pub triggers: Vec<String>,
}

/// Reads lines of "path<TAB>name<TAB>state<TAB>exe<TAB>trigger,trigger".
/// Lines that don't have all five parts, or have a part that's too long, are
/// skipped. Oversized input gives an empty list.
pub fn parse(text: &str) -> Vec<ScheduledTask> {
    if text.len() > MAX_LIST_BYTES {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in text.lines().take(MAX_LINES) {
        let parts: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
        if parts.len() != 5 || parts.iter().any(|p| p.chars().count() > 1024 || p.chars().any(char::is_control)) {
            continue;
        }
        let triggers = parts[4]
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
        out.push(ScheduledTask {
            path: parts[0].trim().to_string(),
            name: parts[1].trim().to_string(),
            state: parts[2].trim().to_string(),
            exe: parts[3].trim().trim_matches('"').to_string(),
            triggers,
        });
    }
    out
}

/// Updaters known by their program's file name, without ".exe".
const BY_FILE: &[(&str, &str)] = &[
    ("googleupdate", "Google Update"),
    ("microsoftedgeupdate", "Microsoft Edge Update"),
    ("onedrivestandaloneupdater", "OneDrive Update"),
    ("adobearm", "Adobe Acrobat Update"),
    ("braveupdate", "Brave Update"),
    ("dropboxupdate", "Dropbox Update"),
    ("softwareupdate", "Apple Software Update"),
    ("jucheck", "Java Update"),
];

/// Updaters whose program has a plain name ("updater.exe"), known by the
/// folder it's in.
const BY_FOLDER: [(&str, &str, &str); 1] = [(r"\google\googleupdater\", "updater", "Google Update")];

/// The updater's name, when the task starts one FrameForge knows.
pub fn updater_name(exe: &str) -> Option<&'static str> {
    let lower = exe.to_lowercase().replace('/', "\\");
    let file = lower.rsplit('\\').next().unwrap_or(&lower);
    let file = file.strip_suffix(".exe").unwrap_or(file);
    for (folder, f, name) in BY_FOLDER.iter() {
        if lower.contains(folder) && file == *f {
            return Some(name);
        }
    }
    let (_, name) = BY_FILE.iter().find(|(f, _)| *f == file)?;
    // Apple's updater has a common file name: only in Apple's own folder.
    if *name == "Apple Software Update" && !lower.contains(r"\apple software update\") {
        return None;
    }
    Some(name)
}

/// The known updaters among the tasks, each name once, in the order seen.
/// Turned-off tasks and Windows' own are left out.
pub fn updaters(tasks: &[ScheduledTask]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tasks {
        if t.state.eq_ignore_ascii_case("disabled") || t.path.to_lowercase().starts_with(r"\microsoft\") {
            continue;
        }
        if let Some(name) = updater_name(&t.exe) {
            if !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The Scheduled updaters row: Info only, no points off, and only when
/// there's one to list.
pub fn checks(tasks: &[ScheduledTask]) -> Vec<Check> {
    let names = updaters(tasks);
    if names.is_empty() {
        return Vec::new();
    }
    let lead = if names.len() == 1 {
        "1 updater runs on a schedule".to_string()
    } else {
        format!("{} updaters run on a schedule", names.len())
    };
    vec![Check::new(
        "Scheduled updaters",
        Status::Info,
        format!("{lead}: {}", names.join(", ")),
        0,
        "Each one can start while you play and cause a hitch while it checks or downloads. FrameForge only lists them. If one keeps lining up with hitches in an fps test, its app's own settings are the place to change it",
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\\\tGoogleUpdateTaskMachineUA\tReady\tC:\\Program Files (x86)\\Google\\Update\\GoogleUpdate.exe\tTime\n\
\\GoogleSystem\\GoogleUpdater\\\tGoogleUpdaterTaskSystem\tReady\t\"C:\\Program Files (x86)\\Google\\GoogleUpdater\\131.0.6727.0\\updater.exe\"\tLogon,Daily\n\
\\\tMicrosoftEdgeUpdateTaskMachineCore\tReady\tC:\\Program Files (x86)\\Microsoft\\EdgeUpdate\\MicrosoftEdgeUpdate.exe\tLogon,Daily\n\
\\\tAdobe Acrobat Update Task\tDisabled\tC:\\Program Files (x86)\\Common Files\\Adobe\\ARM\\1.0\\AdobeARM.exe\tLogon\n\
\\\tOneDrive Standalone Update Task-S-1-5-21\tReady\t%localappdata%\\Microsoft\\OneDrive\\OneDriveStandaloneUpdater.exe\tTime\n\
\\\tSomeAntivirusUpdate\tReady\tC:\\Program Files\\AV\\avupdate.exe\tDaily\n\
\\Microsoft\\Windows\\Defrag\\\tScheduledDefrag\tReady\tC:\\Windows\\system32\\defrag.exe\tWeekly\n\
\\\tupdater\tReady\tC:\\Tools\\updater.exe\tDaily\n\
\\\tbroken line\n";

    #[test]
    fn reads_the_list() {
        let t = parse(LIST);
        assert_eq!(t.len(), 8, "the broken line is skipped");
        assert_eq!(
            t[1].exe, r"C:\Program Files (x86)\Google\GoogleUpdater\131.0.6727.0\updater.exe",
            "quotes go"
        );
        assert_eq!(t[1].triggers, vec!["Logon".to_string(), "Daily".to_string()]);
        assert!(parse(&"a".repeat(MAX_LIST_BYTES + 1)).is_empty());
        assert!(parse("a\tb\tc\td\u{7}\te").is_empty(), "control character");
    }

    #[test]
    fn only_known_updaters_are_listed_once() {
        let names = updaters(&parse(LIST));
        assert_eq!(
            names,
            vec![
                "Google Update".to_string(),
                "Microsoft Edge Update".to_string(),
                "OneDrive Update".to_string()
            ]
        );
    }

    #[test]
    fn plain_names_need_their_folder() {
        assert_eq!(updater_name(r"C:\Tools\updater.exe"), None);
        assert_eq!(
            updater_name(r"C:\Program Files\Google\GoogleUpdater\1.0\updater.exe"),
            Some("Google Update")
        );
        assert_eq!(updater_name(r"C:\Other\SoftwareUpdate.exe"), None);
        assert_eq!(
            updater_name(r"C:\Program Files (x86)\Apple Software Update\SoftwareUpdate.exe"),
            Some("Apple Software Update")
        );
        assert_eq!(updater_name("GOOGLEUPDATE.EXE"), Some("Google Update"));
        assert_eq!(updater_name(""), None);
    }

    #[test]
    fn the_row_is_info_only() {
        let c = checks(&parse(LIST));
        assert_eq!(c.len(), 1);
        assert_eq!(
            (c[0].area.as_str(), c[0].status, c[0].penalty),
            ("Scheduled updaters", Status::Info, 0)
        );
        assert_eq!(
            c[0].detail,
            "3 updaters run on a schedule: Google Update, Microsoft Edge Update, OneDrive Update"
        );
        assert!(checks(&[]).is_empty());
        let one = parse("\\\tx\tReady\tC:\\a\\BraveUpdate.exe\tLogon");
        assert_eq!(checks(&one)[0].detail, "1 updater runs on a schedule: Brave Update");
    }
}
