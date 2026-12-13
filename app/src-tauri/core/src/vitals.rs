//! System Status: the math behind the live tab. A rolling 60-second series
//! for each sparkline, network speed from Windows' byte counters, and the
//! top programs list with its tags. Nothing here reads the PC or changes
//! it; the Windows side hands in numbers. The program list is read-only:
//! TweakHawk never closes or ends a program from it.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::model::ProcessSample;
use crate::noise;

/// Seconds of history each sparkline keeps.
pub const SERIES_POINTS: usize = 60;

/// How many programs the table shows.
pub const TOP_PROCESSES: usize = 15;

/// The last `cap` readings, oldest first. Readings that aren't real numbers
/// are skipped, so one bad second can't break a sparkline.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    cap: usize,
    points: Vec<f64>,
}

impl Series {
    pub fn new(cap: usize) -> Series {
        Series { cap: cap.max(1), points: Vec::new() }
    }

    pub fn push(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        if self.points.len() == self.cap {
            self.points.remove(0);
        }
        self.points.push(value);
    }

    pub fn points(&self) -> &[f64] {
        &self.points
    }

    pub fn last(&self) -> Option<f64> {
        self.points.last().copied()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

/// Network speed in bytes per second from Windows' "Network Interface"
/// counters, one (adapter, bytes per second) pair each: the adapters added
/// up. Tunnel adapters (isatap, Teredo, 6to4) carry the same traffic again,
/// so they're left out. None when Windows gave no usable reading.
pub fn net_total(items: &[(String, f64)]) -> Option<f64> {
    let mut sum = 0.0;
    let mut any = false;
    for (name, v) in items {
        let n = name.to_ascii_lowercase();
        if n.contains("isatap") || n.contains("teredo") || n.contains("6to4") || n.contains("loopback") {
            continue;
        }
        if v.is_finite() && *v >= 0.0 {
            sum += v;
            any = true;
        }
    }
    any.then_some(sum)
}

/// CPU percent of the whole PC from a program's CPU time. `cpu_100ns` is the
/// change in its kernel plus user time (100-nanosecond units, as Windows
/// counts it), over `wall_ms` of real time, on `cores` logical cores.
pub fn cpu_percent(cpu_100ns: u64, wall_ms: u64, cores: u32) -> f64 {
    if wall_ms == 0 || cores == 0 {
        return 0.0;
    }
    let busy_ms = cpu_100ns as f64 / 10_000.0;
    (busy_ms * 100.0 / (wall_ms as f64 * f64::from(cores))).clamp(0.0, 100.0)
}

/// Why a program in the table has a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Tag {
    /// Part of Windows itself.
    Windows,
    /// Draws an overlay inside games (Check my PC's overlay list).
    Overlay,
    /// Runs in the background: cloud sync, widgets, RGB and device apps
    /// (Check my PC's background noise lists).
    Background,
    /// A preinstalled app from the radar's list.
    Preinstalled,
}

/// Programs from preinstalled apps on the radar's list (bloat.rs), by the
/// names their processes run as. Only for the tag; nothing acts on it.
pub const PREINSTALLED: &[&str] = &[
    "phoneexperiencehost",
    "yourphone",
    "clipchamp",
    "solitaire",
    "cortana",
    "searchapp-cortana",
    "pad.console.host",
    "microsoft.media.player-video",
    "hpjumpstartbridge",
];

/// The tag for a program name (with or without ".exe", any case).
pub fn tag(name: &str) -> Option<Tag> {
    let bare = noise::bare(name);
    if noise::OVERLAYS.contains(&bare.as_str()) {
        Some(Tag::Overlay)
    } else if noise::CLOUD.contains(&bare.as_str()) || noise::WIDGETS.contains(&bare.as_str()) || noise::RGB.contains(&bare.as_str()) {
        Some(Tag::Background)
    } else if PREINSTALLED.contains(&bare.as_str()) {
        Some(Tag::Preinstalled)
    } else if noise::is_windows_own(&bare) {
        Some(Tag::Windows)
    } else {
        None
    }
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ProcessRow {
    pub name: String,
    /// How many processes of that name were added together.
    pub count: u32,
    pub cpu: f64,
    pub ram_mb: f64,
    pub tag: Option<Tag>,
}

/// How the table is sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Ram,
    Cpu,
    Name,
}

/// Adds up programs that run as many processes (Chrome, Discord), tags each
/// one, sorts it and keeps the top `keep`. The "System Idle Process" and
/// "System" (the kernel) aren't programs you'd look for, so they drop out.
pub fn top(rows: &[ProcessSample], sort: SortBy, keep: usize) -> Vec<ProcessRow> {
    let mut counts: Vec<(String, u32)> = Vec::new();
    for r in rows {
        let b = noise::bare(&r.name);
        match counts.iter_mut().find(|(n, _)| *n == b) {
            Some((_, c)) => *c += 1,
            None => counts.push((b, 1)),
        }
    }
    let mut out: Vec<ProcessRow> = noise::group(rows)
        .into_iter()
        .filter(|p| {
            let b = noise::bare(&p.name);
            b != "system idle process" && b != "system" && b != "idle" && b != "[system process]"
        })
        .map(|p| {
            let b = noise::bare(&p.name);
            ProcessRow {
                count: counts.iter().find(|(n, _)| *n == b).map_or(1, |(_, c)| *c),
                tag: tag(&p.name),
                cpu: p.cpu.clamp(0.0, 100.0),
                ram_mb: (p.ram_mb.max(0.0) * 10.0).round() / 10.0,
                name: p.name,
            }
        })
        .collect();
    match sort {
        SortBy::Ram => out.sort_by(|a, b| b.ram_mb.total_cmp(&a.ram_mb).then_with(|| a.name.cmp(&b.name))),
        SortBy::Cpu => out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then_with(|| b.ram_mb.total_cmp(&a.ram_mb))),
        SortBy::Name => out.sort_by_key(|a| a.name.to_lowercase()),
    }
    out.truncate(keep);
    out
}

/// One fixed drive's space for the Storage card.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DriveSpace {
    /// Like "C:".
    pub drive: String,
    pub free_bytes: u64,
    pub size_bytes: u64,
    /// Windows is on it.
    pub system: bool,
    /// A Steam, Epic or Xbox app library is on it.
    pub games: bool,
}

/// The drives the Storage card shows: Windows' drive first, then game
/// drives, then the rest, by letter. Drives with no size drop out.
pub fn order_drives(mut drives: Vec<DriveSpace>) -> Vec<DriveSpace> {
    drives.retain(|d| d.size_bytes > 0);
    drives.sort_by(|a, b| b.system.cmp(&a.system).then(b.games.cmp(&a.games)).then(a.drive.cmp(&b.drive)));
    drives
}

/// Percent of a drive in use, to one decimal.
pub fn used_percent(d: &DriveSpace) -> f64 {
    if d.size_bytes == 0 {
        return 0.0;
    }
    let used = d.size_bytes.saturating_sub(d.free_bytes);
    (used as f64 * 1000.0 / d.size_bytes as f64).round() / 10.0
}

/// What the System Status tab gets every second.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Vitals {
    /// Upload and download in bytes per second. None for the first reading
    /// and after an adapter reset.
    pub net_up: Option<f64>,
    pub net_down: Option<f64>,
    pub cores: u32,
    pub drives: Vec<DriveSpace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, cpu: f64, ram_mb: f64) -> ProcessSample {
        ProcessSample { name: name.into(), cpu, ram_mb }
    }

    #[test]
    fn series_keeps_the_last_sixty() {
        let mut s = Series::new(SERIES_POINTS);
        for i in 0..75 {
            s.push(f64::from(i));
        }
        assert_eq!(s.points().len(), 60);
        assert_eq!(s.points()[0], 15.0);
        assert_eq!(s.last(), Some(74.0));
        s.push(f64::NAN);
        s.push(f64::INFINITY);
        assert_eq!(s.last(), Some(74.0), "bad readings are skipped");
        s.clear();
        assert!(s.points().is_empty());
        assert_eq!(Series::new(0).cap, 1);
    }

    #[test]
    fn network_adds_adapters_and_skips_tunnels() {
        let items = vec![
            ("Intel(R) Ethernet Controller I225-V".to_string(), 1_000.0),
            ("Realtek Wi-Fi".to_string(), 500.0),
            ("isatap.{1234}".to_string(), 9_999.0),
            ("Teredo Tunneling Pseudo-Interface".to_string(), 9_999.0),
            ("Broken".to_string(), f64::NAN),
            ("Negative".to_string(), -5.0),
        ];
        assert_eq!(net_total(&items), Some(1_500.0));
        assert_eq!(net_total(&[]), None);
        assert_eq!(net_total(&[("x".to_string(), f64::NAN)]), None);
        assert_eq!(net_total(&[("x".to_string(), 0.0)]), Some(0.0));
    }

    #[test]
    fn cpu_percent_over_all_cores() {
        // 1 second of CPU time over 1 second on 8 cores = 12.5%.
        assert_eq!(cpu_percent(10_000_000, 1_000, 8), 12.5);
        assert_eq!(cpu_percent(10_000_000, 0, 8), 0.0);
        assert_eq!(cpu_percent(10_000_000, 1_000, 0), 0.0);
        assert_eq!(cpu_percent(u64::MAX, 1, 1), 100.0);
    }

    #[test]
    fn tags_come_from_the_existing_lists() {
        assert_eq!(tag("Discord.exe"), Some(Tag::Overlay));
        assert_eq!(tag("OneDrive.exe"), Some(Tag::Background));
        assert_eq!(tag("iCUE"), Some(Tag::Background));
        assert_eq!(tag("Widgets.exe"), Some(Tag::Background));
        assert_eq!(tag("PhoneExperienceHost.exe"), Some(Tag::Preinstalled));
        assert_eq!(tag("explorer.exe"), Some(Tag::Windows));
        assert_eq!(tag("cs2.exe"), None);
        assert_eq!(tag(""), None);
    }

    #[test]
    fn top_groups_tags_sorts_and_cuts() {
        let rows = vec![
            p("chrome.exe", 2.0, 300.0),
            p("chrome.exe", 1.5, 500.0),
            p("Discord.exe", 0.4, 400.0),
            p("System Idle Process", 90.0, 0.0),
            p("System", 1.0, 0.1),
            p("cs2.exe", 30.0, 3000.0),
        ];
        let by_ram = top(&rows, SortBy::Ram, 15);
        assert_eq!(by_ram.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["cs2", "chrome", "Discord"]);
        let chrome = &by_ram[1];
        assert_eq!((chrome.count, chrome.cpu, chrome.ram_mb), (2, 3.5, 800.0));
        assert_eq!(by_ram[2].tag, Some(Tag::Overlay));
        let by_cpu = top(&rows, SortBy::Cpu, 2);
        assert_eq!(by_cpu.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["cs2", "chrome"]);
        let by_name = top(&rows, SortBy::Name, 15);
        assert_eq!(by_name[0].name, "chrome");
        assert!(top(&[], SortBy::Ram, 15).is_empty());
    }

    #[test]
    fn odd_process_numbers_are_kept_sane() {
        let rows = vec![p("x.exe", -5.0, -10.0), p("y.exe", 250.0, 12.34)];
        let t = top(&rows, SortBy::Cpu, 15);
        assert_eq!(t[0].cpu, 100.0);
        assert_eq!(t[1].cpu, 0.0);
        assert_eq!(t[1].ram_mb, 0.0);
        assert_eq!(t[0].ram_mb, 12.3);
    }

    fn d(drive: &str, system: bool, games: bool, size: u64) -> DriveSpace {
        DriveSpace { drive: drive.into(), free_bytes: size / 4, size_bytes: size, system, games }
    }

    #[test]
    fn drives_in_order() {
        let list = order_drives(vec![d("E:", false, false, 10), d("D:", false, true, 10), d("C:", true, false, 10), d("F:", false, false, 0)]);
        assert_eq!(list.iter().map(|d| d.drive.as_str()).collect::<Vec<_>>(), vec!["C:", "D:", "E:"]);
        assert_eq!(used_percent(&list[0]), 80.0);
        assert_eq!(used_percent(&d("Z:", false, false, 0)), 0.0);
    }
}
