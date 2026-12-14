//! Reads the per-game health line's three inputs. Strictly read-only:
//! - registry keys are opened with `winreg::RegKey::open_subkey`, which asks
//!   for `KEY_READ` only;
//! - a running game is opened with `PROCESS_QUERY_LIMITED_INFORMATION` only,
//!   asked one question (`GetProcessInformation`, power throttling) and
//!   closed at once. Nothing is written, set, or started.
//!
//! Keys read:
//! - `HKCU\Software\Microsoft\GameBar` (`AutoGameModeEnabled`, `AllowAutoGameMode`)
//! - `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` (every value)
//! - `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` (every value;
//!   flags set "for all users")

use frameforge_core::game_health::{self, GameHealth, GameModeRaw, LayersRaw, ProcessRaw, ThrottleRead};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::types::FromRegValue;
use winreg::RegKey;

use super::sys::{self, PowerThrottling};
use super::{processes, scan};

const GAMEBAR_SUBKEY: &str = r"Software\Microsoft\GameBar";
const LAYERS_SUBKEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

fn describe(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        "Windows said access denied".to_string()
    } else {
        e.to_string()
    }
}

/// A DWORD value; None when missing or not a number.
fn dword(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value::<u32, _>(name).ok()
}

fn game_mode_raw() -> GameModeRaw {
    let mut raw = GameModeRaw { build: scan::windows_build(), ..GameModeRaw::default() };
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey(GAMEBAR_SUBKEY) {
        Ok(key) => {
            raw.auto_game_mode = dword(&key, "AutoGameModeEnabled");
            raw.allow_auto_game_mode = dword(&key, "AllowAutoGameMode");
        }
        // No key yet: Windows' default.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => raw.error = Some(describe(&e)),
    }
    raw
}

/// One Layers key. `whose` names it in a failure reason, so the screen can
/// say which list couldn't be read.
fn layers_raw(root: &RegKey, whose: &str) -> LayersRaw {
    match root.open_subkey(LAYERS_SUBKEY) {
        Ok(key) => LayersRaw::Values(
            key.enum_values()
                .flatten()
                .filter(|(name, _)| !name.is_empty())
                // Text values only; anything else isn't a flag line.
                .filter_map(|(name, value)| String::from_reg_value(&value).ok().map(|text| (name, text)))
                .collect(),
        ),
        // No key: no program has compatibility flags.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => LayersRaw::Values(vec![]),
        Err(e) => LayersRaw::Failed(format!("{} ({whose})", describe(&e))),
    }
}

/// This account's flags, then the all-users flags.
fn all_layers() -> [LayersRaw; 2] {
    [layers_raw(&RegKey::predef(HKEY_CURRENT_USER), "this account"), layers_raw(&RegKey::predef(HKEY_LOCAL_MACHINE), "all users")]
}

/// Asks Windows whether one running program is in Efficiency Mode.
fn throttle(pid: u32) -> ThrottleRead {
    // Safety: a handle (or null) that we close below. Query rights only.
    let handle = unsafe { sys::OpenProcess(sys::PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return ThrottleRead::Failed;
    }
    let mut t = PowerThrottling { version: sys::PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
    // Safety: `t` is a local of the size passed.
    let ok = unsafe {
        sys::GetProcessInformation(handle, sys::PROCESS_POWER_THROTTLING, (&mut t as *mut PowerThrottling).cast(), std::mem::size_of::<PowerThrottling>() as u32)
    } != 0;
    // Safety: the handle opened above, closed once.
    unsafe {
        sys::CloseHandle(handle);
    }
    if ok {
        ThrottleRead::Read { control_mask: t.control_mask, state_mask: t.state_mask }
    } else {
        ThrottleRead::Failed
    }
}

/// Every running program as (lowercased name, pid), or None when Windows
/// couldn't list them.
fn running() -> Option<Vec<(String, u32)>> {
    let mut list = Vec::new();
    processes::each(|name, pid| {
        list.push((name.to_lowercase(), pid));
        false
    })
    .then_some(list)
}

/// The health line for each saved game. Strictly read-only.
pub fn check(exes: &[String]) -> Vec<GameHealth> {
    let games = game_health::clean_list(exes);
    if games.is_empty() {
        return vec![];
    }
    let gm = game_mode_raw();
    let layers = all_layers();
    let procs = running();
    games
        .iter()
        .map(|exe| {
            let process = match &procs {
                None => ProcessRaw::ListFailed,
                Some(list) => ProcessRaw::Copies(list.iter().filter(|(n, _)| n == exe).map(|(_, pid)| throttle(*pid)).collect()),
            };
            game_health::interpret(exe, &gm, &process, &layers)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this PC's values; changes nothing. Run with --ignored.
    #[test]
    #[ignore]
    fn live_game_health_reads_this_pc() {
        let me = std::env::current_exe().unwrap();
        let exe = me.file_name().unwrap().to_string_lossy().to_string();
        let lines = check(&[exe.clone(), "explorer.exe".into(), "not-a-real-game-xyz.exe".into()]);
        for l in &lines {
            println!("{} gm={:?} eff={:?} compat={:?} flags={:?}", l.exe, l.game_mode, l.efficiency, l.compat, l.flags);
        }
        assert_eq!(lines.len(), 3);
        assert!(["normal", "eco"].contains(&lines[0].efficiency.state.as_str()), "our own process answers with query-limited rights");
        assert_eq!(lines[2].efficiency.state, "notRunning");
    }
}
