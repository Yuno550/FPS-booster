//! The Background apps tab (the rules are in core/src/bgapps.rs):
//! - Chrome and Edge: their own policies, backed up in backup.json first,
//!   so the card's Undo and Undo everything put them back.
//! - Discord: hardware acceleration in its settings file, only while it's
//!   closed, backed up in apps-backup.json first.
//! - Wallpaper Engine: stopped by Game mode and started again after, with
//!   its own command line.
//! - The cost meter: RAM, CPU and graphics card use per app. Only reads.
//!
//! Every change is read back. Nothing here closes a program.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use frameforge_core::backup::{registry_id, Backup, UndoStep};
use frameforge_core::bgapps::{self, AppsBackup, BgAppsReport, BgAppsResult, CostRow, DiscordInstall, DiscordUndo, PolicyReads, WallpaperState};
use frameforge_core::history::Status;
use frameforge_core::preview;

use super::{files, footprint, history, live, processes, registry as reg, sys};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

fn policy_reads(backup: &Backup) -> PolicyReads {
    let mut r = PolicyReads {
        chrome: super::packages::has_app_path("chrome.exe"),
        edge: super::packages::has_app_path("msedge.exe"),
        ..PolicyReads::default()
    };
    for (_, path, name) in bgapps::POLICY_PLACES {
        if let Some(why) = reg::read_error(path, name) {
            r.problem = Some(why);
        } else if reg::read(path, name).is_some_and(|d| d.as_u32().is_none()) {
            r.problem = Some(format!("{name} holds something other than a number"));
        }
        r.values.push(reg::read_u32(path, name));
        r.ours.push(backup.has(&registry_id(path, name)));
    }
    r
}

fn appdata() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute())
}

fn discord_file(folder: &str) -> Option<PathBuf> {
    bgapps::discord_build(folder)?;
    Some(appdata()?.join(folder).join("settings.json"))
}

/// Discord's settings text, refused when the file is a link or too big.
fn read_discord(path: &std::path::Path) -> Result<String, String> {
    if files::is_redirect(path) {
        return Err("the settings file is a link to somewhere else, so it was left alone".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("couldn't read the settings file ({e})"))?;
    if meta.len() as usize > bgapps::DISCORD_MAX_BYTES {
        return Err("the settings file is bigger than a settings file should be, so it was left alone".into());
    }
    std::fs::read_to_string(path).map_err(|e| format!("couldn't read the settings file ({e})"))
}

fn running_names() -> Vec<String> {
    processes::running().into_iter().map(|n| n.to_lowercase()).collect()
}

fn discord_installs(saved: &AppsBackup, running: &[String]) -> Vec<DiscordInstall> {
    let mut out = Vec::new();
    for (folder, exe, name) in bgapps::DISCORD_BUILDS {
        let Some(path) = discord_file(folder) else { continue };
        if !path.exists() {
            continue;
        }
        let (hw_accel, problem) = match read_discord(&path).and_then(|t| bgapps::discord_hw_accel(&t)) {
            Ok(v) => (v, None),
            Err(e) => (None, Some(e)),
        };
        out.push(DiscordInstall {
            folder: folder.into(),
            name: name.into(),
            running: running.iter().any(|r| r.eq_ignore_ascii_case(exe)),
            hw_accel,
            ours: saved.has(folder),
            problem,
        });
    }
    out
}

fn wallpaper_running(running: &[String]) -> bool {
    running.iter().any(|r| bgapps::is_wallpaper_exe(r))
}

/// The whole tab. Only reads.
pub fn read() -> BgAppsReport {
    let backup = files::backup_or_empty();
    let saved = files::load_apps_backup().unwrap_or_default();
    let running = running_names();
    report(&backup, &saved, &running)
}

fn report(backup: &Backup, saved: &AppsBackup, running: &[String]) -> BgAppsReport {
    let reads = policy_reads(backup);
    let discord = discord_installs(saved, running);
    let mut cards: Vec<bgapps::Card> = ["chrome-memsaver", "chrome-hwaccel", "edge-sleeping-tabs", "edge-hwaccel"]
        .iter()
        .map(|id| bgapps::policy_card(id, &reads))
        .collect();
    cards.push(bgapps::discord_card(&discord));
    BgAppsReport {
        admin: super::scan::is_admin(),
        cards,
        discord,
        wallpaper: WallpaperState { running: wallpaper_running(running), stopped_by_us: files::wallpaper_marked() },
    }
}

fn result(changed: bool, note: impl Into<String>) -> BgAppsResult {
    BgAppsResult { changed, note: note.into(), report: read() }
}

// ---------------------------------------------------------------------------
// Changing
// ---------------------------------------------------------------------------

/// Turns one card's setting on (or off), backing up first.
pub fn set(card: &str, choice: &str) -> Result<BgAppsResult, String> {
    if bgapps::is_policy_card(card) {
        let (changed, note) = set_policy(card, choice)?;
        return Ok(result(changed, note));
    }
    if card == "discord-hwaccel" && choice == "off" {
        let (changed, note) = set_discord()?;
        return Ok(result(changed, note));
    }
    Err(format!("\"{card}\" isn't a setting the Background apps tab changes"))
}

/// Puts one card back to how it was before TweakHawk.
pub fn undo(card: &str) -> Result<BgAppsResult, String> {
    if bgapps::is_policy_card(card) {
        let (changed, note) = undo_policy(card)?;
        return Ok(result(changed, note));
    }
    if card == "discord-hwaccel" {
        let (changed, note) = undo_discord()?;
        return Ok(result(changed, note));
    }
    Err(format!("\"{card}\" isn't a setting the Background apps tab changes"))
}

fn values_text(places: &[(&str, &str)]) -> String {
    places.iter().map(|(p, n)| format!("{n}: {}", preview::value_text(reg::read(p, n).as_ref()))).collect::<Vec<_>>().join("; ")
}

fn set_policy(card: &str, choice: &str) -> Result<(bool, String), String> {
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    let reads = policy_reads(&backup);
    let targets = bgapps::policy_targets(card, choice, &reads)?;
    let name = bgapps::card_name(card);
    if targets.is_empty() {
        return Ok((false, format!("{name} was already set that way.")));
    }
    if !super::scan::is_admin() {
        return Err("needs TweakHawk running as administrator, because browser policies are for the whole PC".into());
    }
    let places = bgapps::card_places(card);
    let before = values_text(&places);
    let mut failed = None;
    for t in targets {
        // Backed up and saved first, then written and read back.
        if let Err(e) = reg::set_with_backup(&mut backup, t.path, t.name, t.new) {
            failed = Some(e);
            break;
        }
    }
    let after = values_text(&places);
    let browser = if card.starts_with("chrome") { "Chrome" } else { "Edge" };
    match failed {
        None => {
            let mut note = format!("{name} is set. {browser} may say it's managed by your organization.");
            if card.ends_with("hwaccel") {
                note.push_str(&format!(" It takes effect the next time {browser} starts."));
            } else {
                note.push_str(&format!(" {browser} picks it up within 15 minutes, or when it restarts."));
            }
            let history_note = history::app_change(card, name, &before, &after, Status::Applied);
            Ok((true, join(note, history_note)))
        }
        Some(e) => {
            let _ = history::app_change(card, name, &before, "Partly applied, use Undo", Status::Failed);
            Err(e)
        }
    }
}

fn undo_policy(card: &str) -> Result<(bool, String), String> {
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    let name = bgapps::card_name(card);
    let places = bgapps::card_places(card);
    if !places.iter().any(|(p, n)| backup.has(&registry_id(p, n))) {
        return Ok((false, format!("TweakHawk hasn't changed {name}, so there's nothing to put back.")));
    }
    if !super::scan::is_admin() {
        return Err("needs TweakHawk running as administrator, because browser policies are for the whole PC".into());
    }
    let before = values_text(&places);
    let mut problems = Vec::new();
    for (path, value) in &places {
        let result = match backup.undo_step_for(path, value) {
            None => continue,
            Some(UndoStep::SetRegistry { path, name, data, .. }) => reg::restore(&path, &name, &data),
            Some(UndoStep::DeleteRegistry { path, name, .. }) => reg::delete(&path, &name),
            Some(UndoStep::Broken { reason, .. }) => Err(reason),
            Some(_) => Err("the saved value can't be read, so it was left alone".into()),
        };
        match result {
            Ok(()) => backup.remove(&registry_id(path, value)),
            Err(e) => problems.push(format!("{value}: {e}")),
        }
    }
    if backup.entries.is_empty() {
        files::retire_backup()?;
    } else {
        files::save_backup(&mut backup)?;
    }
    let after = values_text(&places);
    if !problems.is_empty() {
        let _ = history::app_change(card, name, &before, "Partly put back, try Undo again", Status::Failed);
        return Err(problems.join(" "));
    }
    let history_note = history::app_change(card, name, &before, &after, Status::PutBack);
    Ok((true, join(format!("{name} is back to how it was."), history_note)))
}

fn join(note: String, extra: Option<String>) -> String {
    match extra {
        Some(e) => format!("{note} {e}"),
        None => note,
    }
}

/// Turns Discord's hardware acceleration off in every build that's closed.
/// An open build is left alone: Discord writes its file back when it quits.
fn set_discord() -> Result<(bool, String), String> {
    let _lock = files::lock_backup()?;
    let mut saved = files::load_apps_backup()?;
    let running = running_names();
    let builds = discord_installs(&saved, &running);
    if builds.is_empty() {
        return Err("Discord isn't installed for this Windows account, so nothing changed".into());
    }
    if let Some(open) = builds.iter().find(|b| b.running) {
        return Err(format!("{} is open. Quit it from the tray first (right-click its icon, Quit Discord), then try again", open.name));
    }
    let mut changed = Vec::new();
    let mut problems = Vec::new();
    for b in &builds {
        if let Some(why) = &b.problem {
            problems.push(format!("{}: {why}", b.name));
            continue;
        }
        if b.hw_accel == Some(false) {
            continue;
        }
        match set_one_discord(&mut saved, &b.folder, false) {
            Ok(()) => changed.push(b.name.clone()),
            Err(e) => problems.push(format!("{}: {e}", b.name)),
        }
    }
    if !problems.is_empty() && changed.is_empty() {
        return Err(problems.join(" "));
    }
    if changed.is_empty() {
        return Ok((false, "Discord's hardware acceleration was already off.".into()));
    }
    let list = changed.join(", ");
    let history_note = history::app_change("discord-hwaccel", bgapps::card_name("discord-hwaccel"), &format!("{list}: on"), &format!("{list}: off"), Status::Applied);
    let mut note = format!("Hardware acceleration is off in {list}. It takes effect when you open Discord.");
    if !problems.is_empty() {
        note.push_str(&format!(" Left alone: {}", problems.join(" ")));
    }
    Ok((true, join(note, history_note)))
}

/// Backs up, writes and reads back one build's file. Discord must be closed.
fn set_one_discord(saved: &mut AppsBackup, folder: &str, on: bool) -> Result<(), String> {
    let path = discord_file(folder).ok_or("that isn't a Discord folder TweakHawk changes")?;
    let text = read_discord(&path)?;
    let before = bgapps::discord_hw_accel(&text)?;
    let new_text = bgapps::discord_set(&text, on)?;
    // Saved before the change, like every other fix.
    saved.record(folder, before, on);
    files::save_apps_backup(saved)?;
    files::write_safely(&path, &new_text).map_err(|e| format!("couldn't save the settings file ({e})"))?;
    match read_discord(&path).and_then(|t| bgapps::discord_hw_accel(&t)) {
        Ok(Some(v)) if v == on => Ok(()),
        _ => Err("the settings file didn't keep the new value".into()),
    }
}

/// Puts Discord's setting back in every build TweakHawk changed. A build
/// that's open is left for later; one changed in Discord since keeps it.
fn undo_discord() -> Result<(bool, String), String> {
    let _lock = files::lock_backup()?;
    let mut saved = files::load_apps_backup()?;
    if saved.is_empty() {
        return Ok((false, "TweakHawk hasn't changed Discord, so there's nothing to put back.".into()));
    }
    let (back, problems) = undo_discord_saved(&mut saved);
    files::save_apps_backup(&mut saved)?;
    if !problems.is_empty() {
        if !back.is_empty() {
            let _ = history::app_change("discord-hwaccel", bgapps::card_name("discord-hwaccel"), "Off", &format!("Put back in {}", back.join(", ")), Status::PutBack);
        }
        return Err(problems.join(" "));
    }
    let history_note = history::app_change("discord-hwaccel", bgapps::card_name("discord-hwaccel"), "Off", "Back to how it was", Status::PutBack);
    Ok((true, join("Discord's hardware acceleration is back to how it was. It takes effect when you open Discord.".into(), history_note)))
}

/// Undoes every saved build it can. Returns the names put back and the problems.
fn undo_discord_saved(saved: &mut AppsBackup) -> (Vec<String>, Vec<String>) {
    let running = running_names();
    let mut back = Vec::new();
    let mut problems = Vec::new();
    for entry in saved.discord.clone() {
        let Some((folder, exe, name)) = bgapps::discord_build(&entry.folder) else {
            // Not a Discord folder: someone else wrote it. Dropped.
            saved.remove(&entry.folder);
            continue;
        };
        if running.iter().any(|r| r.eq_ignore_ascii_case(exe)) {
            problems.push(format!("{name} is open, so it was left for later. Quit it from the tray and press Undo again."));
            continue;
        }
        let Some(path) = discord_file(folder) else {
            problems.push(format!("{name}: couldn't find the settings folder"));
            continue;
        };
        if !path.exists() {
            // Uninstalled or reset since: nothing to put back.
            saved.remove(folder);
            continue;
        }
        let outcome = read_discord(&path).and_then(|text| {
            let now = bgapps::discord_hw_accel(&text)?;
            let new_text = match bgapps::discord_undo(&entry, now) {
                DiscordUndo::Leave => return Ok(()),
                DiscordUndo::Set(v) => bgapps::discord_set(&text, v)?,
                DiscordUndo::Remove => bgapps::discord_remove(&text)?,
            };
            files::write_safely(&path, &new_text).map_err(|e| format!("couldn't save the settings file ({e})"))?;
            let check = read_discord(&path).and_then(|t| bgapps::discord_hw_accel(&t))?;
            if check == entry.before {
                Ok(())
            } else {
                Err("the settings file didn't keep the old value".into())
            }
        });
        match outcome {
            Ok(()) => {
                saved.remove(folder);
                back.push(name.to_string());
            }
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    (back, problems)
}

/// For Undo everything: Discord's setting, if TweakHawk changed it.
pub fn undo_all_apps() -> Result<frameforge_core::model::UndoReport, String> {
    let _lock = files::lock_backup()?;
    let mut saved = files::load_apps_backup()?;
    if saved.is_empty() {
        return Ok(frameforge_core::model::UndoReport { nothing_to_undo: true, ..Default::default() });
    }
    let (back, problems) = undo_discord_saved(&mut saved);
    files::save_apps_backup(&mut saved)?;
    if !back.is_empty() {
        let _ = history::app_change("discord-hwaccel", bgapps::card_name("discord-hwaccel"), "Off", &format!("Put back in {}", back.join(", ")), Status::PutBack);
    }
    Ok(frameforge_core::model::UndoReport { restored: back.len() as u32, left: problems, ..Default::default() })
}

// ---------------------------------------------------------------------------
// Wallpaper Engine
// ---------------------------------------------------------------------------

/// The running copy of Wallpaper Engine's own program, from Windows.
fn wallpaper_program() -> Option<String> {
    let mut found = None;
    processes::each(|name, pid| {
        if !bgapps::is_wallpaper_exe(&name) {
            return false;
        }
        found = processes::image_path(pid).filter(|p| bgapps::is_wallpaper_exe(bgapps::file_name(p)));
        found.is_some()
    });
    found
}

/// Whether TweakHawk may start this copy of Wallpaper Engine: only from
/// Program Files, or a Steam library when not elevated (see
/// `bgapps::wallpaper_path_allowed`).
fn wallpaper_trusted(program: &str) -> bool {
    let program_files: Vec<String> = [sys::FOLDERID_PROGRAM_FILES, sys::FOLDERID_PROGRAM_FILES_X86]
        .iter()
        .filter_map(sys::known_folder)
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let elevated = super::scan::is_admin();
    let steam = if elevated { Vec::new() } else { super::games::steam_library_paths() };
    bgapps::wallpaper_path_allowed(program, &program_files, &steam, elevated)
}

const WALLPAPER_UNTRUSTED: &str = "Wallpaper Engine wasn't stopped: TweakHawk only starts it from Program Files, or from a Steam library when TweakHawk isn't running as administrator.";

/// Runs "wallpaper64.exe -control stop" (or play), waiting a few seconds at most.
fn wallpaper_control(command: &str) -> Result<(), String> {
    let program = wallpaper_program().ok_or("Wallpaper Engine isn't running")?;
    if !wallpaper_trusted(&program) {
        return Err("it isn't in Program Files or a Steam library".into());
    }
    let mut child = Command::new(&program)
        .args(["-control", command])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Wallpaper Engine didn't answer ({e})"))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Wallpaper Engine didn't answer in time".into());
            }
        }
    }
}

/// Game mode on: stops Wallpaper Engine if it's running, and remembers that
/// TweakHawk did, so only then does Game mode off start it again.
pub fn wallpaper_stop() -> String {
    if files::wallpaper_marked() {
        return bgapps::wallpaper_note(true, false).into();
    }
    let Some(program) = wallpaper_program() else {
        return String::new();
    };
    if !wallpaper_trusted(&program) {
        return WALLPAPER_UNTRUSTED.into();
    }
    // The mark first: if TweakHawk closes right after, the next Game mode
    // off still starts it again.
    if let Err(e) = files::set_wallpaper_mark() {
        return format!("Wallpaper Engine wasn't stopped: {e}");
    }
    match wallpaper_control("stop") {
        Ok(()) => bgapps::wallpaper_note(true, false).into(),
        Err(e) => {
            let _ = files::clear_wallpaper_mark();
            format!("Wallpaper Engine wasn't stopped: {e}.")
        }
    }
}

/// Game mode off: starts Wallpaper Engine again, only if Game mode stopped it.
pub fn wallpaper_play() -> String {
    if !files::wallpaper_marked() {
        return String::new();
    }
    if wallpaper_program().is_none() {
        // Closed since: nothing to start again.
        let _ = files::clear_wallpaper_mark();
        return String::new();
    }
    match wallpaper_control("play") {
        Ok(()) => {
            let _ = files::clear_wallpaper_mark();
            bgapps::wallpaper_note(false, true).into()
        }
        Err(e) => format!("Wallpaper Engine wasn't started again: {e}. Open it from the tray to start it."),
    }
}

// ---------------------------------------------------------------------------
// The cost meter
// ---------------------------------------------------------------------------

/// Each process's id and CPU time at one reading.
type CpuTimes = Vec<(u32, u64)>;
/// The last reading: when, and each process's CPU time, for the next CPU percent.
static LAST: Mutex<Option<(Instant, CpuTimes)>> = Mutex::new(None);
/// The GPU Engine counters, opened on the first reading and kept.
static GPU: Mutex<Option<Option<live::Counters>>> = Mutex::new(None);

/// RAM, CPU and graphics card use per app family. Only reads. The first
/// call has no CPU or GPU numbers yet: a rate needs two readings.
pub fn cost() -> Vec<CostRow> {
    let list = footprint::list();
    let gpu_readings = {
        let mut gpu = GPU.lock().unwrap_or_else(|e| e.into_inner());
        let counters = gpu.get_or_insert_with(|| live::Counters::open(&[r"\GPU Engine(*)\Utilization Percentage"]));
        counters.as_ref().and_then(|c| if c.collect() { c.values(0) } else { None })
    };
    let now = Instant::now();
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let mut times: Vec<(u32, u64)> = Vec::new();
    let mut rows: Vec<(CostRow, Vec<u32>, u64, u64, bool)> = Vec::new();
    for (pid, _, name) in &list {
        let Some(family) = bgapps::family_of(name) else { continue };
        let Some((time, ram)) = footprint::read(*pid) else { continue };
        times.push((*pid, time));
        let at = match rows.iter().position(|(r, ..)| r.family == family) {
            Some(i) => i,
            None => {
                rows.push((CostRow { family: family.into(), ..CostRow::default() }, Vec::new(), 0, 0, true));
                rows.len() - 1
            }
        };
        let (row, pids, t_now, t_before, fair) = &mut rows[at];
        row.count += 1;
        row.ram += ram;
        pids.push(*pid);
        *t_now += time;
        match last.as_ref().and_then(|(_, was)| was.iter().find(|(p, _)| p == pid)) {
            Some((_, before)) => *t_before += *before,
            // A process that started since: no fair difference for it yet.
            None => *fair = false,
        }
    }
    let elapsed = last.as_ref().map(|(at, _)| now.duration_since(*at).as_millis() as u64);
    let out = rows
        .into_iter()
        .map(|(mut row, pids, t_now, t_before, fair)| {
            row.cpu = match elapsed {
                Some(ms) if fair => frameforge_core::footprint::cpu_percent(t_before, t_now, ms, cores),
                _ => None,
            };
            row.gpu = gpu_readings.as_ref().map(|r| bgapps::gpu_for(r, &pids));
            row
        })
        .collect();
    *last = Some((now, times));
    out
}
