//! "Start with Windows": TweakHawk's own line in the current user's Run
//! list, and how to tell it from other apps' lines. Plain text work, so it's
//! tested on any computer; the app in `src-tauri/src` reads and writes it.
//!
//! The line is `"C:\...\TweakHawk.exe" --tray`. With `--tray` the window
//! starts hidden in the tray, so signing in to Windows stays quick.

use crate::model::StartupItem;

/// The current user's Run list. Only this user's, never all users' (HKLM),
/// so it needs no administrator.
pub const RUN_KEY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's on/off switch for lines in `RUN_KEY`.
pub const APPROVED_KEY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The value's name in `RUN_KEY`. Named before the rename to TweakHawk and
/// kept: backups, Undo (here and in fps-booster.ps1) and the recovery kit
/// all know this name. Task Manager shows the program's own name, not this.
pub const RUN_NAME: &str = "FrameForge";
/// The program's file names: TweakHawk.exe since the rename, frameforge.exe
/// before it (and for a plain `cargo` build).
pub const EXE_NAMES: [&str; 2] = ["tweakhawk.exe", "frameforge.exe"];
/// Starts with the window hidden in the tray.
pub const TRAY_ARG: &str = "--tray";

/// The text written to the Run list for this program path.
pub fn run_command(exe: &str) -> String {
    format!("\"{exe}\" {TRAY_ARG}")
}

/// The program path at the start of a Run line: inside the quotes, or up to
/// the first space without them. None when the line is empty.
pub fn command_exe(command: &str) -> Option<&str> {
    let c = command.trim();
    let path = if let Some(rest) = c.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        c.split_whitespace().next()?
    };
    let path = path.trim();
    (!path.is_empty()).then_some(path)
}

/// True when the Run line starts this program (same path, any letter case).
pub fn is_ours(command: &str, exe: &str) -> bool {
    command_exe(command).is_some_and(|p| p.eq_ignore_ascii_case(exe.trim()))
}

/// True when TweakHawk was started from the Run list (`--tray`).
pub fn started_in_tray<I: IntoIterator<Item = S>, S: AsRef<str>>(args: I) -> bool {
    args.into_iter().any(|a| a.as_ref().eq_ignore_ascii_case(TRAY_ARG))
}

/// What the one-copy-at-a-time check decides from Windows' answer when
/// TweakHawk opens its named mutex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instance {
    /// No other copy: keep the mutex and run.
    First,
    /// Another copy has it: bring that one forward and quit.
    AlreadyRunning,
    /// Windows refused for another reason: run anyway, since two copies
    /// are better than none.
    CantTell,
}

/// `got_handle`: Windows gave a handle. `error`: its last error right after.
/// Access denied means the mutex is there but was made by a copy running
/// as administrator without shared permissions (an older TweakHawk), so
/// another copy is running.
pub fn instance_verdict(got_handle: bool, error: u32) -> Instance {
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    match (got_handle, error) {
        (true, ERROR_ALREADY_EXISTS) | (false, ERROR_ACCESS_DENIED) => Instance::AlreadyRunning,
        (true, _) => Instance::First,
        (false, _) => Instance::CantTell,
    }
}

/// What to do at start, from TweakHawk's own lock and the lock an older
/// copy (from when the app was called FrameForge) uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// Nothing else is running: start.
    Run,
    /// TweakHawk is already running: bring it forward and quit.
    ShowRunning,
    /// An old FrameForge copy is running: say so and quit, since two copies
    /// would both change the same settings.
    OldCopyRunning,
}

/// `new` is TweakHawk's own lock, `old` the old FrameForge lock. When either
/// can't be told, start anyway: two copies are better than none.
pub fn claim_decision(new: Instance, old: Instance) -> Claim {
    match (new, old) {
        (Instance::AlreadyRunning, _) => Claim::ShowRunning,
        (_, Instance::AlreadyRunning) => Claim::OldCopyRunning,
        _ => Claim::Run,
    }
}

/// Shown when an old FrameForge copy is running.
pub const OLD_COPY_TITLE: &str = "TweakHawk";
pub const OLD_COPY_TEXT: &str = "An older copy of this app, called FrameForge, is still running.\n\n\
Close it first: right-click its icon by the clock and pick Quit. Then open TweakHawk again.";

/// TweakHawk's own line, so the scan never offers to turn it off: the
/// person switches it in Settings.
pub fn is_frameforge(item: &StartupItem) -> bool {
    !item.machine
        && item.name.eq_ignore_ascii_case(RUN_NAME)
        && command_exe(&item.command).is_some_and(|p| {
            p.rsplit(['\\', '/']).next().is_some_and(|f| EXE_NAMES.iter().any(|n| f.eq_ignore_ascii_case(n)))
        })
}

/// What Settings shows about "Start with Windows".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct StartupStatus {
    /// The Run list starts this copy of TweakHawk.
    pub on: bool,
    /// The Run list has a TweakHawk line for another copy (an old folder).
    pub other_copy: bool,
    /// Task Manager's Startup tab has it switched off, so Windows skips it.
    pub off_in_task_manager: bool,
}

/// Works out the status from the Run line (if any) and Task Manager's bytes.
pub fn status(command: Option<&str>, approved: Option<&[u8]>, exe: &str) -> StartupStatus {
    let Some(command) = command else { return StartupStatus::default() };
    let ours = is_ours(command, exe);
    StartupStatus {
        on: ours,
        other_copy: !ours,
        off_in_task_manager: !crate::parse::startup_enabled(approved),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Sam\AppData\Local\TweakHawk\TweakHawk.exe";

    #[test]
    fn command_round_trips() {
        let c = run_command(EXE);
        assert_eq!(c, format!("\"{EXE}\" --tray"));
        assert_eq!(command_exe(&c), Some(EXE));
        assert!(is_ours(&c, EXE));
        assert!(is_ours(&c.to_uppercase(), EXE), "Windows paths ignore case");
        assert!(started_in_tray(["frameforge.exe", "--tray"]));
        assert!(!started_in_tray(["frameforge.exe"]));
    }

    #[test]
    fn other_lines_are_not_ours() {
        assert_eq!(command_exe(r"C:\Tools\app.exe -min"), Some(r"C:\Tools\app.exe"));
        assert_eq!(command_exe("  "), None);
        assert_eq!(command_exe("\"\""), None);
        assert!(!is_ours(r#""C:\Old\TweakHawk.exe" --tray"#, EXE));
        assert!(!is_ours(r#""C:\Users\Sam\AppData\Local\TweakHawk\TweakHawk.exe.bak" --tray"#, EXE));
    }

    #[test]
    fn status_from_the_registry() {
        assert_eq!(status(None, None, EXE), StartupStatus::default());
        let ours = run_command(EXE);
        assert_eq!(status(Some(&ours), None, EXE), StartupStatus { on: true, other_copy: false, off_in_task_manager: false });
        assert!(status(Some(&ours), Some(&[3, 0, 0, 0]), EXE).off_in_task_manager);
        assert!(!status(Some(&ours), Some(&[2, 0, 0, 0]), EXE).off_in_task_manager);
        let old = status(Some(r#""D:\TweakHawk\TweakHawk.exe" --tray"#), None, EXE);
        assert!(!old.on && old.other_copy);
    }

    #[test]
    fn the_scan_skips_frameforge_only() {
        let item = |name: &str, command: &str, machine: bool| StartupItem {
            name: name.into(),
            command: command.into(),
            machine,
            approved_key: APPROVED_KEY.into(),
            approved_bytes: None,
        };
        assert!(is_frameforge(&item(RUN_NAME, &run_command(EXE), false)));
        assert!(!is_frameforge(&item(RUN_NAME, r"C:\evil\other.exe", false)), "a line with our name that starts something else");
        // A line from before the rename, starting the old program name, is ours too.
        assert!(is_frameforge(&item(RUN_NAME, r#""C:\Users\Sam\AppData\Local\FrameForge\frameforge.exe" --tray"#, false)));
        assert_eq!(RUN_NAME, "FrameForge", "kept so old backups and Undo still match");
        assert!(!is_frameforge(&item(RUN_NAME, &run_command(EXE), true)), "all users: not ours");
        assert!(!is_frameforge(&item("Discord", r"C:\Discord\Update.exe", false)));
        let items = [item(RUN_NAME, &run_command(EXE), false), item("Spotify", r"C:\Spotify\Spotify.exe", false)];
        let offered: Vec<_> = crate::rules::startup_offer(&items).iter().map(|i| i.name.clone()).collect();
        assert_eq!(offered, ["Spotify"]);
    }

    /// Regression: a copy that isn't administrator, started while one that
    /// is was running, got "access denied" and ran as a second copy.
    #[test]
    fn instance_check_counts_access_denied_as_running() {
        assert_eq!(instance_verdict(true, 0), Instance::First);
        assert_eq!(instance_verdict(true, 183), Instance::AlreadyRunning);
        assert_eq!(instance_verdict(false, 5), Instance::AlreadyRunning);
        assert_eq!(instance_verdict(false, 1450), Instance::CantTell);
    }

    /// Regression: an old FrameForge copy used another lock name, so
    /// TweakHawk started alongside it and both changed the same settings.
    #[test]
    fn an_old_frameforge_copy_stops_tweakhawk_from_starting() {
        use Instance::*;
        assert_eq!(claim_decision(First, First), Claim::Run);
        assert_eq!(claim_decision(First, AlreadyRunning), Claim::OldCopyRunning);
        assert_eq!(claim_decision(AlreadyRunning, AlreadyRunning), Claim::ShowRunning);
        assert_eq!(claim_decision(AlreadyRunning, First), Claim::ShowRunning);
        assert_eq!(claim_decision(CantTell, AlreadyRunning), Claim::OldCopyRunning);
        assert_eq!(claim_decision(First, CantTell), Claim::Run);
        assert_eq!(claim_decision(CantTell, CantTell), Claim::Run);
        assert!(OLD_COPY_TEXT.contains("FrameForge") && !OLD_COPY_TEXT.contains('\u{2014}'));
    }
}
