//! The System Status tab's extra numbers: network up and down, each fixed
//! drive's free room, and the busiest programs. CPU, GPU and memory come
//! from live.rs, the same reading as Home's "Right now". Everything here
//! only reads, and only while the tab shows (the screen stops asking in
//! Gaming Mode or when the window is hidden).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use frameforge_core::model::ProcessSample;
use frameforge_core::vitals::{self, DriveSpace, ProcessRow, SortBy, Vitals};

use super::live::Counters;
use super::sys::{self, MemoryCounters, PROCESS_QUERY_LIMITED_INFORMATION};
use super::{games, processes};

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(root: *const u16, free_to_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
}

/// The network counters, kept open: bytes per second is a rate, so each
/// reading compares with the one before. Some(None) means Windows refused
/// to count, so it isn't asked again.
static NET: Mutex<Option<Option<Counters>>> = Mutex::new(None);

/// Drives change rarely, so they're read every few seconds, not every one.
static DRIVES: Mutex<Option<(Instant, Vec<DriveSpace>)>> = Mutex::new(None);
const DRIVES_EVERY: Duration = Duration::from_secs(5);

/// The game drives are read from the launchers' files once a minute.
static GAME_DRIVES: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
const GAME_DRIVES_EVERY: Duration = Duration::from_secs(60);

/// The last process reading: when, and each process's CPU time.
static LAST: Mutex<Option<(Instant, HashMap<u32, u64>)>> = Mutex::new(None);

fn network() -> (Option<f64>, Option<f64>) {
    let mut net = NET.lock().unwrap_or_else(|e| e.into_inner());
    match &*net {
        None => {
            // First call: open it. The first numbers come a second later.
            *net = Some(Counters::open(&[r"\Network Interface(*)\Bytes Sent/sec", r"\Network Interface(*)\Bytes Received/sec"]));
            (None, None)
        }
        Some(None) => (None, None),
        Some(Some(c)) => {
            if !c.collect() {
                return (None, None);
            }
            let up = c.values(0).and_then(|v| vitals::net_total(&v));
            let down = c.values(1).and_then(|v| vitals::net_total(&v));
            (up, down)
        }
    }
}

fn space(drive: &str) -> Option<(u64, u64)> {
    let root = sys::wide(&format!("{drive}\\"));
    let (mut caller, mut total, mut free) = (0u64, 0u64, 0u64);
    // Safety: a 0-ended path and three places for Windows to write into.
    let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut caller, &mut total, &mut free) } != 0;
    ok.then_some((free, total))
}

fn game_drives() -> Vec<String> {
    let mut cached = GAME_DRIVES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = cached.as_ref() {
        if at.elapsed() < GAME_DRIVES_EVERY {
            return list.clone();
        }
    }
    let list = games::game_drive_letters();
    *cached = Some((Instant::now(), list.clone()));
    list
}

/// Each fixed drive's free room, Windows' drive first, then game drives.
pub fn drive_spaces() -> Vec<DriveSpace> {
    let mut cached = DRIVES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = cached.as_ref() {
        if at.elapsed() < DRIVES_EVERY {
            return list.clone();
        }
    }
    let system = sys::windows_folder().to_string_lossy().chars().take(2).collect::<String>().to_ascii_uppercase();
    let on_games = game_drives();
    let list = vitals::order_drives(
        games::fixed_drive_letters()
            .into_iter()
            .filter_map(|d| {
                let (free, size) = space(&d)?;
                Some(DriveSpace { system: d == system, games: on_games.contains(&d), drive: d, free_bytes: free, size_bytes: size })
            })
            .collect(),
    );
    *cached = Some((Instant::now(), list.clone()));
    list
}

pub fn read() -> Vitals {
    let (net_up, net_down) = network();
    Vitals {
        net_up,
        net_down,
        cores: std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1),
        drives: drive_spaces(),
    }
}

/// One process's CPU time (100 ns units) and private memory (bytes).
fn times(pid: u32) -> Option<(u64, u64)> {
    // Safety: a handle (or null) that we close below.
    let handle = unsafe { sys::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let (mut created, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
    // Safety: four u64 boxes, the size of FILETIME.
    let ok_times = unsafe { sys::GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user) } != 0;
    let mut mem = MemoryCounters::new();
    // Safety: `mem.cb` says how big our box is, as the docs require.
    let ok_mem = unsafe { sys::K32GetProcessMemoryInfo(handle, &mut mem, mem.cb) } != 0;
    unsafe {
        sys::CloseHandle(handle);
    }
    (ok_times && ok_mem).then(|| (kernel.saturating_add(user), mem.private_usage as u64))
}

/// The busiest programs, added up by name, top 15. CPU use is since the
/// last call (0 on the first). Programs Windows protects (like its own
/// security parts) can't be read and don't show.
pub fn top_processes(sort: &str) -> Vec<ProcessRow> {
    let sort = match sort {
        "cpu" => SortBy::Cpu,
        "name" => SortBy::Name,
        _ => SortBy::Ram,
    };
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
    let mut seen: Vec<(String, u32)> = Vec::new();
    processes::each(|name, pid| {
        seen.push((name, pid));
        false
    });
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let wall_ms = last.as_ref().map(|(at, _)| now.duration_since(*at).as_millis() as u64);
    let mut times_now: HashMap<u32, u64> = HashMap::with_capacity(seen.len());
    let mut samples = Vec::with_capacity(seen.len());
    for (name, pid) in seen {
        if pid == 0 {
            continue;
        }
        let Some((cpu_time, ram)) = times(pid) else { continue };
        times_now.insert(pid, cpu_time);
        let cpu = match (wall_ms, last.as_ref().and_then(|(_, m)| m.get(&pid))) {
            (Some(ms), Some(&before)) if ms > 0 => vitals::cpu_percent(cpu_time.saturating_sub(before), ms, cores),
            _ => 0.0,
        };
        samples.push(ProcessSample { name, cpu, ram_mb: ram as f64 / 1_048_576.0 });
    }
    *last = Some((now, times_now));
    vitals::top(&samples, sort, vitals::TOP_PROCESSES)
}
