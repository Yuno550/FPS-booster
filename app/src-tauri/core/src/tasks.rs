//! Other companies' scheduled tasks: updaters and helpers that Task
//! Scheduler starts by itself (when you sign in, every hour, every day). One
//! that starts in the middle of a game can cause a hitch.
//!
//! The "Scheduled updaters" row only lists the updaters TweakHawk knows by
//! name. The "sched-tasks" fix lets the person turn off tasks they pick, one
//! by one, and none is picked for them. Windows' own tasks (under
//! \Microsoft\), security, driver, backup and anti-cheat tasks, and tasks
//! that run a Windows program are never offered. Undo only ever turns a task
//! back on: TweakHawk never deletes, creates, runs or stops a task.

use crate::model::{Check, Status, TaskChoice};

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

/// The updater's name, when the task starts one TweakHawk knows.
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
        "Each one can start while you play and cause a hitch while it checks or downloads. If one keeps lining up with hitches in an fps test, you can turn its task off in Fixes (optional), and Undo turns it back on. That app may then only update when you open it",
    )]
}

/// The most tasks the fix offers, so the list stays short enough to read.
pub const MAX_OFFER: usize = 40;

/// Never offered, on top of the startup list's security, audio, graphics
/// and touchpad words: a task with one of these anywhere in its folder,
/// name or program keeps something safe or working.
const PROTECTED_TASK: &[&str] = &[
    "Antivirus",
    "Security",
    "Firewall",
    "Backup",
    "Driver",
    "Firmware",
    "Recovery",
    "Restore",
    "BitLocker",
    "AntiCheat",
    "BattlEye",
    "BEService",
    "Vanguard",
    "FACEIT",
    "PunkBuster",
    // Microsoft Edge Update also patches WebView2, which draws TweakHawk's
    // own window and many other apps, so it keeps getting security fixes.
    "EdgeUpdate",
    // Security suites, anywhere (like AutoUpdateMalwarebytes). ESET and AVG are
    // too short for that, so they stay word-start only in PROTECTED_STARTUP.
    "TrendMicro",
    "Trend Micro",
    "F-Secure",
    "WithSecure",
    "GDATA",
    "G DATA",
    "Emsisoft",
    "Comodo",
    "Xcitium",
    "ZoneAlarm",
    "CrowdStrike",
    "SentinelOne",
    "Sophos",
    "Malwarebytes",
    "Webroot",
    "Avast",
    "Avira",
];

/// Short ones, matched only at the start of a word so "EAC" doesn't hit
/// "Research".
const PROTECTED_TASK_WORDS: &[&str] = &["BIOS", "TPM", "VPN", "EAC", "vgc", "AV"];

/// A task's full name, the way Task Scheduler shows it: its folder (which
/// always ends in "\") and its name. This is also the fix's id for it.
pub fn task_id(t: &ScheduledTask) -> String {
    format!("{}{}", t.path, t.name)
}

/// Splits a full task name into its folder and name, when it's one
/// TweakHawk may turn off or back on: a folder that starts and ends with
/// "\", not Windows' own, and a plain name with no wildcard, quote, control
/// character or "\". Anything else is None, so a damaged backup or a
/// planted id can't aim at another task.
pub fn split_task_id(id: &str) -> Option<(&str, &str)> {
    if id.is_empty() || id.chars().count() > 512 {
        return None;
    }
    let cut = id.rfind('\\')?;
    let (path, name) = (&id[..=cut], &id[cut + 1..]);
    let bad = |c: char| c.is_control() || matches!(c, '*' | '?' | '[' | ']' | '"' | '`' | '$');
    if !path.starts_with('\\') || path.contains("\\\\") || path.chars().any(bad) {
        return None;
    }
    if name.trim().is_empty() || name != name.trim() || name.chars().any(bad) {
        return None;
    }
    if path.to_lowercase().starts_with(r"\microsoft\") {
        return None;
    }
    Some((path, name))
}

/// True when the task's program is one of Windows' own (cmd, rundll32,
/// PowerShell...) or has no folder, so TweakHawk can't tell what it does.
fn runs_a_windows_program(exe: &str) -> bool {
    let lower = exe.trim().to_lowercase().replace('/', "\\");
    if !lower.contains('\\') {
        return true;
    }
    let windows_dir = lower
        .strip_prefix("%windir%\\")
        .or_else(|| lower.strip_prefix("%systemroot%\\"))
        .or_else(|| lower.strip_prefix("%systemdrive%\\windows\\"))
        .is_some()
        || lower.get(1..).is_some_and(|rest| rest.starts_with(":\\windows\\"));
    windows_dir
}

/// True when TweakHawk never offers this task.
fn is_protected_task(t: &ScheduledTask) -> bool {
    let text = format!("{} {} {}", t.path, t.name, t.exe);
    crate::parse::is_protected_startup(&t.name, &format!("{} {}", t.path, t.exe))
        || PROTECTED_TASK.iter().any(|w| crate::parse::contains_word(&text, w, false))
        || PROTECTED_TASK_WORDS.iter().any(|w| crate::parse::contains_word(&text, w, true))
}

/// The tasks the fix offers: on now (Ready or Running), not Windows' own,
/// not protected, running a program outside Windows' folder, with a name
/// TweakHawk can turn off and back on exactly. At most `MAX_OFFER`, in the
/// order Task Scheduler listed them.
pub fn task_offer(tasks: &[ScheduledTask]) -> Vec<&ScheduledTask> {
    tasks
        .iter()
        .filter(|t| t.state.eq_ignore_ascii_case("ready") || t.state.eq_ignore_ascii_case("running"))
        .filter(|t| !t.exe.trim().is_empty() && !runs_a_windows_program(&t.exe))
        .filter(|t| !is_protected_task(t))
        .filter(|t| split_task_id(&task_id(t)) == Some((t.path.as_str(), t.name.as_str())))
        .take(MAX_OFFER)
        .collect()
}

/// What starts the task, in words, from Task Scheduler's trigger names.
pub fn when_words(triggers: &[String]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for t in triggers {
        let w = match t.to_lowercase().as_str() {
            "logon" => "When you sign in",
            "boot" => "When Windows starts",
            "daily" => "Every day",
            "weekly" => "Every week",
            "monthly" | "monthlydow" => "Every month",
            "time" => "At set times",
            "idle" => "When the PC is idle",
            "sessionstatechange" => "When you lock or unlock",
            "event" => "When Windows logs an event",
            "registration" => "When it's set up",
            _ => "Another way",
        };
        if !out.contains(&w) {
            out.push(w);
        }
    }
    if out.is_empty() {
        "Only when something starts it".into()
    } else {
        out.join(", ")
    }
}

/// The fix's list: one switch per offered task, none switched on for you.
pub fn task_choices(tasks: &[ScheduledTask]) -> Vec<TaskChoice> {
    task_offer(tasks)
        .into_iter()
        .map(|t| TaskChoice {
            id: task_id(t),
            name: t.name.clone(),
            folder: t.path.clone(),
            program: t.exe.clone(),
            when: when_words(&t.triggers),
            updater: updater_name(&t.exe).map(str::to_string),
            selected: false,
        })
        .collect()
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
    fn windows_own_programs_by_any_spelling() {
        assert!(runs_a_windows_program(r"%SystemDrive%\Windows\System32\rundll32.exe"));
        assert!(runs_a_windows_program(r"%windir%\system32\cmd.exe"));
        assert!(runs_a_windows_program(r"C:\Windows\System32\cmd.exe"));
        assert!(!runs_a_windows_program(r"%SystemDrive%\Tools\updater.exe"));
    }

    #[test]
    fn security_suite_tasks_are_never_offered() {
        let task = |name: &str, exe: &str| ScheduledTask {
            path: "\\".into(),
            name: name.into(),
            state: "Ready".into(),
            exe: exe.into(),
            triggers: vec!["Daily".into()],
        };
        for (name, exe) in [
            ("AutoUpdateMalwarebytes", r"C:\Tools\mbupdate.exe"),
            ("Trend Micro Updater", r"C:\Tools\tmupdate.exe"),
            ("WithSecure Check", r"C:\Tools\ws.exe"),
            ("Daily", r"C:\Program Files\SentinelOne\Sentinel Agent\update.exe"),
        ] {
            assert!(is_protected_task(&task(name, exe)), "{name}");
        }
        assert!(!is_protected_task(&task("GoogleUpdateTaskMachineUA", r"C:\Program Files (x86)\Google\Update\GoogleUpdate.exe")));
    }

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
            "2 updaters run on a schedule: Google Update, OneDrive Update"
        );
        assert!(checks(&[]).is_empty());
        let one = parse("\\\tx\tReady\tC:\\a\\BraveUpdate.exe\tLogon");
        assert_eq!(checks(&one)[0].detail, "1 updater runs on a schedule: Brave Update");
    }

    #[test]
    fn the_offer_leaves_out_what_it_must() {
        let list = "\\\tGoogleUpdateTaskMachineUA\tReady\tC:\\Program Files (x86)\\Google\\Update\\GoogleUpdate.exe\tTime\n\
\\Vendor\\\tHelper\tRunning\tC:\\Program Files\\Vendor\\helper.exe\tLogon\n\
\\Vendor\\\tOff already\tDisabled\tC:\\Program Files\\Vendor\\helper.exe\tLogon\n\
\\Vendor\\\tShell task\tReady\tC:\\Windows\\System32\\rundll32.exe\tDaily\n\
\\Vendor\\\tBare\tReady\tcmd.exe\tDaily\n\
\\Vendor\\\tSysRoot\tReady\t%SystemRoot%\\system32\\cmd.exe\tDaily\n\
\\\tNvTmRep\tReady\tC:\\Program Files\\NVIDIA Corporation\\nvtm.exe\tDaily\n\
\\\tAcme Backup\tReady\tC:\\Program Files\\Acme\\job.exe\tDaily\n\
\\\tVendor Security Scan\tReady\tC:\\Program Files\\Acme\\scan.exe\tDaily\n\
\\\tAnticheat\tReady\tC:\\Program Files\\EasyAntiCheat\\EasyAntiCheat.exe\tBoot\n\
\\\tWeird*\tReady\tC:\\Program Files\\Acme\\a.exe\tDaily\n\
\\\tCOM handler\tReady\t\tLogon\n\
\\\tMicrosoftEdgeUpdateTaskMachineUA\tReady\tC:\\Program Files (x86)\\Microsoft\\EdgeUpdate\\MicrosoftEdgeUpdate.exe\tTime\n\
\\Microsoft\\Office\\\tOffice Feature Updates\tReady\tC:\\Program Files\\Microsoft Office\\sdxhelper.exe\tLogon\n";
        let offer: Vec<String> = task_offer(&parse(list)).iter().map(|t| task_id(t)).collect();
        assert_eq!(offer, vec![r"\GoogleUpdateTaskMachineUA".to_string(), r"\Vendor\Helper".to_string()]);
        let many: String = (0..60).map(|i| format!("\\\tt{i}\tReady\tC:\\A\\a.exe\tDaily\n")).collect();
        assert_eq!(task_offer(&parse(&many)).len(), MAX_OFFER);
    }

    #[test]
    fn only_exact_third_party_names_split() {
        assert_eq!(split_task_id(r"\Vendor\Helper"), Some((r"\Vendor\", "Helper")));
        assert_eq!(split_task_id(r"\Helper"), Some((r"\", "Helper")));
        for bad in [
            "",
            "Helper",
            r"\Microsoft\Windows\Defrag\ScheduledDefrag",
            r"\MICROSOFT\x",
            r"\Vendor\",
            r"\Vendor\*",
            r"\Vendor\a?b",
            "\\Vendor\\a\u{7}",
            r"\Vendor\\a",
            r"\Vendor\ padded",
            r"\Vendor\$x",
        ] {
            assert_eq!(split_task_id(bad), None, "{bad:?}");
        }
        assert_eq!(split_task_id(&format!("\\{}", "a".repeat(600))), None);
    }

    #[test]
    fn choices_are_never_picked_for_you() {
        let c = task_choices(&parse(LIST));
        assert!(!c.is_empty());
        assert!(c.iter().all(|t| !t.selected));
        let g = c.iter().find(|t| t.name == "GoogleUpdaterTaskSystem").unwrap();
        assert_eq!(g.folder, r"\GoogleSystem\GoogleUpdater\");
        assert_eq!(g.id, r"\GoogleSystem\GoogleUpdater\GoogleUpdaterTaskSystem");
        assert_eq!(g.when, "When you sign in, Every day");
        assert_eq!(g.updater.as_deref(), Some("Google Update"));
        assert!(!c.iter().any(|t| t.name == "SomeAntivirusUpdate"), "antivirus is protected");
        assert!(!c.iter().any(|t| t.name.contains("Adobe")), "already off");
        assert_eq!(when_words(&[]), "Only when something starts it");
        assert_eq!(when_words(&["Odd".into(), "Odd2".into()]), "Another way");
    }
}
