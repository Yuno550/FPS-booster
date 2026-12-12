//! The two small files TweakHawk keeps, both in %LOCALAPPDATA%\FpsBooster:
//! - backup.json   : every original value, for Undo. Same file the script uses.
//! - gamemode.json : which power plan to go back to when Game mode turns off.
//! - gpu-backup.json : old GPU driver settings and refresh rate, for Undo.
//! - calm.json : background apps' values from before Game mode calmed them.
//! - running.txt : TweakHawk's process id while it runs (see `calm::needs_recovery`).
//! - known-good.json : "My Known-Good Setup", what a scan found when the PC played well (see `drift`).
//! - history.json : every change applied or put back, for Settings > History (see `history`).
//! - apps-backup.json : Discord's hardware acceleration from before the Background apps tab changed it (see `bgapps`).
//! - wallpaper-stopped.json : Game mode stopped Wallpaper Engine and will start it again.
//! - tools\ : where the person puts Intel's PresentMon for the fps test.

use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{SystemTime, UNIX_EPOCH};

use frameforge_core::backup::Backup;
use frameforge_core::bgapps::AppsBackup;
use frameforge_core::calm::CalmState;
use frameforge_core::drift::KnownGood;
use frameforge_core::gpu_backup::GpuBackup;
use frameforge_core::history::{History, HistoryEntry};
use frameforge_core::model::PowerPlan;
use frameforge_core::parse;

use super::sys;

/// %LOCALAPPDATA%\FpsBooster, asked of Windows itself (the LOCALAPPDATA
/// setting only if Windows won't say). Refused when it, or the folder it's
/// in, is a link or junction: run as administrator, TweakHawk would
/// otherwise write and delete wherever another program pointed it.
pub fn folder() -> Result<PathBuf, String> {
    let local = sys::known_folder(&sys::FOLDERID_LOCAL_APP_DATA)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()))
        .ok_or_else(|| "Windows didn't say where your app data folder is.".to_string())?;
    let dir = local.join("FpsBooster");
    if is_link(&local) || is_link(&dir) {
        return Err(r"%LOCALAPPDATA%\FpsBooster is a link to somewhere else, so TweakHawk left it alone. Delete the link and try again.".into());
    }
    Ok(dir)
}

/// One of TweakHawk's files as it shows in a message: no user name, just
/// %LOCALAPPDATA%\FpsBooster\name (people paste these into bug reports).
fn shown(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    parse::app_file_shown(&name)
}

/// True for a link or junction (the thing itself, not what it points to).
pub(super) fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(path).is_ok_and(|m| parse::is_reparse_point(m.file_attributes()))
}

/// True for a symbolic link or junction that points somewhere else (the
/// thing itself, not what it points to). Unlike `is_link`, a OneDrive Files
/// On-Demand folder or file doesn't count: OneDrive marks those as reparse
/// points too, but they lead nowhere else. Rust asks Windows for the reparse
/// tag and counts only the "points to another name" kinds. Unreadable counts
/// as a link. For folders the person chose, like Documents; TweakHawk's own
/// folder stays on the stricter `is_link`.
pub(super) fn is_redirect(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(m) => m.file_type().is_symlink(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

pub fn backup_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("backup.json"))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Writes a new file next to `path` (name.json.tmp), makes sure it's really
/// on the disk, then swaps it in. A crash or power cut halfway leaves the
/// old file whole instead of an empty or half-written one.
pub(super) fn write_safely(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    // A left-over temp file, or a link put in its place, is removed rather
    // than opened, and the new one must be brand new.
    if fs::symlink_metadata(&tmp).is_ok() {
        fs::remove_file(&tmp)?;
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

static BACKUP_LOCK: Mutex<()> = Mutex::new(());

/// The same name the script uses, so the app and the script (and two copies
/// of the app, one as administrator) take turns too.
// Named before the rename to TweakHawk. Kept, so the app and any copy of
// fps-booster.ps1 still share one lock.
const LOCK_NAME: &str = r"Local\FrameForgeBackup";
/// How long to wait for another copy to finish before saying it's busy.
const LOCK_WAIT_MS: u32 = 15_000;

thread_local! {
    /// How many FilesLocks this thread holds. Only the first one takes the
    /// locks; the others just count, so a function that holds it can call
    /// another that takes it too.
    static HELD: Cell<u32> = const { Cell::new(0) };
}

/// Held while TweakHawk loads and saves backup.json, gpu-backup.json,
/// gamemode.json or calm.json. Both locks are always taken in the same order
/// (this process's, then the shared one) and let go in the other order.
pub struct FilesLock {
    // Fields drop in this order: the shared lock first.
    _named: Option<sys::NamedMutex>,
    _inner: Option<MutexGuard<'static, ()>>,
}

impl Drop for FilesLock {
    fn drop(&mut self) {
        HELD.with(|held| held.set(held.get().saturating_sub(1)));
    }
}

/// Hold this from loading one of TweakHawk's files until the last save, so
/// two actions running at once (say a fix and an Undo, two copies of
/// TweakHawk, or the app and the script) can't write over each other's
/// originals. Taking it again on the same thread while it's held is fine.
pub fn lock_backup() -> Result<FilesLock, String> {
    if HELD.with(Cell::get) > 0 {
        HELD.with(|held| held.set(held.get() + 1));
        return Ok(FilesLock { _named: None, _inner: None });
    }
    // A panic while it was held can't leave a file half-written (see
    // write_safely), so carry on.
    let inner = BACKUP_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let named = sys::NamedMutex::acquire(LOCK_NAME, LOCK_WAIT_MS).map_err(|e| match e {
        sys::MutexError::Busy => "Another TweakHawk window, or fps-booster.ps1, is changing settings right now, so nothing was changed. \
            Finish or close it, then try again."
            .to_string(),
        sys::MutexError::Failed(code) => {
            format!("TweakHawk couldn't take the lock that keeps its backup files safe (Windows error {code}), so nothing was changed.")
        }
    })?;
    HELD.with(|held| held.set(held.get() + 1));
    Ok(FilesLock { _named: Some(named), _inner: Some(inner) })
}

/// Like lock_backup, but never waits: None while a change holds the lock
/// (in this window or another one). For reads that can go ahead without it,
/// like Settings > History, which would otherwise hang until a long change
/// (a scheduled task, a full check) has finished.
pub fn try_lock_backup() -> Option<FilesLock> {
    if HELD.with(Cell::get) > 0 {
        HELD.with(|held| held.set(held.get() + 1));
        return Some(FilesLock { _named: None, _inner: None });
    }
    let inner = match BACKUP_LOCK.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    let named = sys::NamedMutex::acquire(LOCK_NAME, 0).ok()?;
    HELD.with(|held| held.set(held.get() + 1));
    Some(FilesLock { _named: Some(named), _inner: Some(inner) })
}

/// Loads the backup. No file yet = an empty backup.
/// A damaged file is an error, so we never write over someone's originals.
pub fn load_backup() -> Result<Backup, String> {
    let path = backup_path()?;
    if !path.exists() {
        return Ok(Backup::new(&std::env::var("COMPUTERNAME").unwrap_or_default()));
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not open the backup file: {e}"))?;
    // PowerShell's Set-Content -Encoding UTF8 adds an invisible "BOM" mark at the start.
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).map_err(|_| {
        format!(
            "The backup file at {} can't be read, so nothing was changed. Move or rename it to start fresh.",
            shown(&path)
        )
    })
}

/// Saves the backup. Writes a new file next to it first, then swaps it in,
/// so a crash halfway can't leave a half-written backup.
pub fn save_backup(backup: &mut Backup) -> Result<(), String> {
    let path = backup_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    backup.tool = "FpsBooster".into();
    backup.saved = parse::iso_utc(now_secs());
    let json = serde_json::to_string_pretty(backup).map_err(|e| e.to_string())?;
    write_safely(&path, &json).map_err(|e| format!("Could not save the backup: {e}"))
}

/// After a full Undo, keep the old file with a time stamp instead of deleting it.
/// Also notes when, so a recovery kit copy made before now is known to be
/// used up and never puts older values over what you changed since.
pub fn retire_backup() -> Result<(), String> {
    let path = backup_path()?;
    let done = path.with_file_name(format!("backup.json.restored-{}", parse::file_stamp(now_secs())));
    fs::rename(&path, done).map_err(|e| format!("Everything was restored, but the backup file couldn't be renamed: {e}"))?;
    // Best effort: everything is already back, and a missing note only
    // means an old kit copy isn't recognised as used up.
    let _ = mark_undone();
    Ok(())
}

/// undone.json: when everything in the backup was last put back (UTC). The
/// script's -Undo reads it before using a recovery kit copy (see
/// frameforge_core::recovery::kit_used_up).
fn mark_undone() -> Result<(), String> {
    let path = folder()?.join(frameforge_core::recovery::UNDONE_FILE);
    let json = frameforge_core::recovery::undone_json(&parse::iso_utc(now_secs()));
    write_safely(&path, &json).map_err(|e| e.to_string())
}

fn game_mode_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("gamemode.json"))
}

/// Remembers the plan to go back to. If Game mode is already on, the first
/// saved plan is kept.
pub fn save_game_mode_plan(plan: &PowerPlan) -> Result<(), String> {
    let path = game_mode_path()?;
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
    write_safely(&path, &serde_json::to_string(plan).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Changes the plan Game mode goes back to, for a power fix or an Undo made
/// while it is on.
pub fn replace_game_mode_plan(plan: &PowerPlan) -> Result<(), String> {
    let path = game_mode_path()?;
    write_safely(&path, &serde_json::to_string(plan).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// The saved plan, or None if Game mode never switched plans. The file stays
/// until `clear_game_mode_plan`, so a failed switch back can be retried.
pub fn read_game_mode_plan() -> Result<Option<PowerPlan>, String> {
    let path = game_mode_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let plan: PowerPlan = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| format!("The Game mode file at {} can't be read. Delete it to reset.", shown(&path)))?;
    Ok(Some(plan))
}

/// Forgets the saved plan, once Game mode has switched back.
pub fn clear_game_mode_plan() -> Result<(), String> {
    let path = game_mode_path()?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn game_mode_saved() -> bool {
    game_mode_path().map(|p| p.exists()).unwrap_or(false)
}

fn running_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("running.txt"))
}

/// The process id in the running mark, if a run left one.
pub fn running_mark() -> Option<u32> {
    fs::read_to_string(running_path().ok()?).ok()?.trim().parse().ok()
}

/// Leaves the mark for this run.
pub fn set_running_mark() -> Result<(), String> {
    let path = running_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
    write_safely(&path, &std::process::id().to_string()).map_err(|e| e.to_string())
}

/// Removes the mark when TweakHawk closes normally, only if it's this run's.
pub fn clear_running_mark() {
    if running_mark() == Some(std::process::id()) {
        if let Ok(path) = running_path() {
            let _ = fs::remove_file(path);
        }
    }
}

fn gpu_backup_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("gpu-backup.json"))
}

/// Loads the GPU backup. No file = empty. A damaged file is an error, so we
/// never write over someone's originals.
pub fn load_gpu_backup() -> Result<GpuBackup, String> {
    let path = gpu_backup_path()?;
    if !path.exists() {
        return Ok(GpuBackup::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not open the GPU backup file: {e}"))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| {
        format!(
            "The GPU backup file at {} can't be read, so nothing was changed. Move or rename it to start fresh.",
            shown(&path)
        )
    })
}

/// Saves it the same safe way as backup.json. An empty backup removes the file.
pub fn save_gpu_backup(backup: &mut GpuBackup) -> Result<(), String> {
    let path = gpu_backup_path()?;
    if backup.is_empty() {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Could not tidy up the GPU backup: {e}"))?;
        }
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    backup.tool = "TweakHawk".into();
    backup.saved = parse::iso_utc(now_secs());
    let json = serde_json::to_string_pretty(backup).map_err(|e| e.to_string())?;
    write_safely(&path, &json).map_err(|e| format!("Could not save the GPU backup: {e}"))
}

/// The preset in the GPU backup, for the scan. Any problem reads as none.
pub fn applied_preset() -> Option<String> {
    load_gpu_backup().ok().and_then(|b| b.preset)
}

fn calm_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("calm.json"))
}

/// The calmed apps and their old values. No file = none. A damaged file is
/// an error, so the old values are never written over.
pub fn load_calm() -> Result<CalmState, String> {
    let path = calm_path()?;
    if !path.exists() {
        return Ok(CalmState::default());
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not open the background apps file: {e}"))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| format!("The background apps file at {} can't be read. Restart the apps listed in it, then delete it.", shown(&path)))
}

/// Saved the same safe way as backup.json.
pub fn save_calm(state: &CalmState) -> Result<(), String> {
    let path = calm_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    write_safely(&path, &json).map_err(|e| format!("Could not save the background apps file: {e}"))
}

pub fn clear_calm() -> Result<(), String> {
    match fs::remove_file(calm_path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn apps_backup_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("apps-backup.json"))
}

/// Discord's saved setting. No file = empty. A damaged file is an error, so
/// the original is never written over.
pub fn load_apps_backup() -> Result<AppsBackup, String> {
    let path = apps_backup_path()?;
    if !path.exists() {
        return Ok(AppsBackup::default());
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not open the apps backup file: {e}"))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| {
        format!(
            "The apps backup file at {} can't be read, so nothing was changed. Move or rename it to start fresh.",
            shown(&path)
        )
    })
}

/// Saved the same safe way as backup.json. An empty backup removes the file.
pub fn save_apps_backup(backup: &mut AppsBackup) -> Result<(), String> {
    let path = apps_backup_path()?;
    if backup.is_empty() {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Could not tidy up the apps backup: {e}"))?;
        }
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    backup.tool = "TweakHawk".into();
    let json = serde_json::to_string_pretty(backup).map_err(|e| e.to_string())?;
    write_safely(&path, &json).map_err(|e| format!("Could not save the apps backup: {e}"))
}

fn wallpaper_mark_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("wallpaper-stopped.json"))
}

/// Game mode stopped Wallpaper Engine and should start it again.
pub fn wallpaper_marked() -> bool {
    wallpaper_mark_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn set_wallpaper_mark() -> Result<(), String> {
    let path = wallpaper_mark_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
    write_safely(&path, "{\"stopped\": true}").map_err(|e| e.to_string())
}

pub fn clear_wallpaper_mark() -> Result<(), String> {
    match fs::remove_file(wallpaper_mark_path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn calm_saved() -> bool {
    calm_path().map(|p| p.exists()).unwrap_or(false)
}

fn known_good_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("known-good.json"))
}

/// "My Known-Good Setup". No file, a damaged one or one from another
/// version all read as none: it is only ever compared, never restored from
/// directly, so nothing is lost by ignoring a bad copy.
pub fn load_known_good() -> Option<KnownGood> {
    let text = fs::read_to_string(known_good_path().ok()?).ok()?;
    let k: KnownGood = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    k.is_usable().then_some(k)
}

/// Saved the same safe way as backup.json.
pub fn save_known_good(k: &KnownGood) -> Result<(), String> {
    let path = known_good_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    let json = serde_json::to_string_pretty(k).map_err(|e| e.to_string())?;
    write_safely(&path, &json).map_err(|e| format!("Could not save your known-good setup: {e}"))
}

pub fn clear_known_good() -> Result<(), String> {
    match fs::remove_file(known_good_path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Could not remove your known-good setup: {e}")),
    }
}

/// Seconds since 1970, for the known-good copy's date.
pub fn now() -> u64 {
    now_secs()
}

fn history_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("history.json"))
}

/// The change history. No file, or one that's a link, reads as empty. A
/// damaged one is kept as history.json.damaged-<time> and a new one starts:
/// the history is only a record, and it never stops a change or an Undo.
pub fn load_history() -> History {
    let Ok(path) = history_path() else { return History::new() };
    if is_link(&path) || !path.exists() {
        return History::new();
    }
    let Ok(text) = fs::read_to_string(&path) else { return History::new() };
    match serde_json::from_str::<History>(text.trim_start_matches('\u{feff}')) {
        Ok(h) => h.checked(),
        Err(_) => {
            let aside = path.with_file_name(format!("history.json.damaged-{}", parse::file_stamp(now_secs())));
            let _ = fs::rename(&path, aside);
            History::new()
        }
    }
}

/// Adds entries to the end of history.json, the same safe way as
/// backup.json. Call it while holding `lock_backup`, like the script does.
/// A problem comes back as a note for the report, never as an error.
pub fn append_history(entries: Vec<HistoryEntry>) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let result = (|| -> Result<(), String> {
        let path = history_path()?;
        if is_link(&path) {
            return Err("history.json is a link to somewhere else, so it was left alone".into());
        }
        fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
        let mut history = load_history();
        history.push(entries);
        let json = serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?;
        write_safely(&path, &json).map_err(|e| e.to_string())
    })();
    result.err().map(|e| format!("The change worked, but Settings > History couldn't save it ({e})."))
}

/// The backup as it is now, for comparing before and after a change. No
/// file, or one that can't be read, counts as empty.
pub fn backup_or_empty() -> Backup {
    match backup_path() {
        Ok(p) if p.exists() => load_backup().unwrap_or_else(|_| Backup::new("")),
        _ => Backup::new(""),
    }
}

pub fn gpu_backup_or_empty() -> GpuBackup {
    load_gpu_backup().unwrap_or_else(|_| GpuBackup::new())
}
