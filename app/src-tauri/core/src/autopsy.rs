//! Stutter Autopsy: what else was going on when a game hitched.
//!
//! While PresentMon records, the Windows side takes a snapshot once a second
//! (video memory in use, the graphics card's slowdown reasons, the busiest
//! other program by CPU, by disk and by graphics card, programs that just
//! started, and how far Windows held the CPU below its normal speed). This file finds the hitches, frames that
//! took more than twice the median frame time, and lines each one up with the
//! snapshots within 1.5 seconds of it.
//!
//! It only says what lined up, never what caused a hitch: two things at the
//! same moment can still be unrelated. Everything here only reads.

use crate::fps::Frame;
use crate::runs::{NV_ON_BATTERY, NV_POWER_CABLE, NV_POWER_CAP, NV_THERMAL};

/// How far from a hitch a snapshot still counts, in seconds. Snapshots are a
/// second apart and PresentMon starts a moment after the first one.
pub const WINDOW_SECS: f64 = 1.5;
/// A frame this many times the median is a hitch (the same rule as the
/// stutter spike count on Results).
pub const SPIKE_FACTOR: f64 = 2.0;
/// Video memory this full counts as nearly full.
pub const VRAM_FULL_SHARE: f64 = 0.9;
/// A rise this big in one second counts as a jump, in MB.
pub const VRAM_JUMP_MB: f64 = 512.0;
/// Another program using this share of the whole CPU counts as busy.
pub const CPU_BUSY_PCT: f64 = 20.0;
/// Another program reading or writing this fast counts as busy, in MB/s.
pub const DISK_BUSY_MBS: f64 = 40.0;
/// Another program using this much of the graphics card's 3D engine counts
/// as busy, in percent.
pub const GPU_BUSY_PCT: f64 = 10.0;
/// Windows holding the CPU at or below this share of its normal speed counts
/// as held back, in percent. 100 means no limit.
pub const CPU_LIMIT_PCT: f64 = 90.0;
/// A program whose process is this young, in seconds, started since the last
/// snapshot.
pub const STARTED_SECS: f64 = 1.5;
/// At most this many new programs are kept per snapshot.
pub const MAX_STARTED: usize = 5;
/// At most this many findings are shown.
pub const MAX_FINDINGS: usize = 5;

/// One program's load in one snapshot.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct Load {
    pub name: String,
    /// Percent of the whole CPU, or MB/s read and written.
    pub value: f64,
}

/// What was seen in one second of the test.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub struct Snapshot {
    /// Seconds since the test started.
    pub at: f64,
    /// Dedicated video memory in use, in MB.
    pub vram_used_mb: Option<f64>,
    /// The card's dedicated video memory, in MB.
    pub vram_total_mb: Option<f64>,
    /// NVIDIA's slowdown reason bits, when the card is NVIDIA.
    pub nv_reasons: Option<u32>,
    /// The busiest other program by CPU.
    pub top_cpu: Option<Load>,
    /// The busiest other program by disk.
    pub top_disk: Option<Load>,
    /// The other program using the graphics card's 3D engine most, in percent.
    pub top_gpu: Option<Load>,
    /// Programs that started since the last snapshot, not Windows' own.
    pub started: Vec<String>,
    /// Windows' "% Performance Limit": the speed the CPU was allowed, as a
    /// percent of its normal speed. 100 = not held back.
    pub cpu_limit_pct: Option<f64>,
}

/// One thing that lined up with hitches.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct Finding {
    /// "heat", "power", "vramFull", "vramJump", "cpu", "disk", "gpu",
    /// "started" or "cpuLimit".
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// Hitches it lined up with.
    pub hitches: usize,
}

/// The whole autopsy for one test.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub struct Autopsy {
    /// Frames over twice the median.
    pub hitches: usize,
    /// Hitches that lined up with at least one finding.
    pub lined_up: usize,
    pub findings: Vec<Finding>,
    /// Snapshots taken.
    pub samples: usize,
}

/// A hitch: when it ended (seconds since the first frame) and how long it took.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hitch {
    pub at: f64,
    pub ms: f64,
}

/// Frames over twice the median frame time, with when each one ended.
pub fn hitches(frames: &[Frame]) -> Vec<Hitch> {
    let mut sorted: Vec<f64> = frames.iter().map(|f| f.ms).filter(|m| m.is_finite() && *m > 0.0).collect();
    if sorted.len() < 30 {
        return Vec::new();
    }
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // The same median as the Results screen's stutter spikes, so both agree.
    let median = crate::fps::percentile(&sorted, 0.5);
    let mut at_ms = 0.0;
    let mut out = Vec::new();
    for f in frames {
        at_ms += f.ms;
        if f.ms > SPIKE_FACTOR * median {
            out.push(Hitch { at: at_ms / 1000.0, ms: f.ms });
        }
    }
    out
}

/// A program name from Windows' counters ("chrome#3"), cleaned up: the
/// instance number goes, and Windows' totals, the idle count and the game
/// itself are dropped.
pub fn clean_process(name: &str, game: &str) -> Option<String> {
    let base = name.split('#').next().unwrap_or("").trim();
    let lower = base.to_lowercase();
    let game = game.trim().to_lowercase();
    let game = game.strip_suffix(".exe").unwrap_or(&game);
    if base.is_empty() || lower == "_total" || lower == "idle" || lower == game {
        return None;
    }
    Some(base.to_string())
}

/// The pid in a GPU Engine counter's instance name
/// ("pid_1234_luid_0x0_0x0_phys_0_eng_0_engtype_3D"), only for the 3D engine,
/// which is what games draw with. Other engines (video decode, copy) are
/// left out.
pub fn engine_pid_3d(instance: &str) -> Option<u32> {
    let rest = instance.strip_prefix("pid_")?;
    if !instance.to_ascii_lowercase().ends_with("_engtype_3d") {
        return None;
    }
    let digits = rest.split('_').next()?;
    if digits.is_empty() || digits.len() > 10 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The program using the graphics card's 3D engine most, other than the game
/// and Windows' own programs. `engines` is the GPU Engine counter's list,
/// `pids` the Process counter's "ID Process" list (program, pid). A program
/// that runs as many processes is added up on each engine, and its busiest
/// engine counts, as on Task Manager. Two engines or two graphics cards are
/// never added together, since each has its own 100%.
pub fn gpu_user(engines: &[(String, f64)], pids: &[(String, f64)], game: &str) -> Option<Load> {
    // (program, engine, use) with each program's processes added up per engine.
    let mut per_engine: Vec<(String, &str, f64)> = Vec::new();
    for (instance, value) in engines {
        let Some(pid) = engine_pid_3d(instance) else { continue };
        let Some(engine) = crate::live::engine(instance) else { continue };
        if !value.is_finite() || *value <= 0.0 || pid == 0 {
            continue;
        }
        let Some((name, _)) = pids.iter().find(|(_, p)| p.is_finite() && *p >= 0.0 && *p as u32 == pid && p.fract() == 0.0) else { continue };
        let Some(name) = clean_process(name, game) else { continue };
        if crate::noise::is_windows_own(&name) {
            continue;
        }
        match per_engine.iter_mut().find(|(n, e, _)| n.eq_ignore_ascii_case(&name) && *e == engine) {
            Some((_, _, v)) => *v += value,
            None => per_engine.push((name, engine, *value)),
        }
    }
    let mut per_name: Vec<Load> = Vec::new();
    for (name, _, value) in per_engine {
        match per_name.iter_mut().find(|l| l.name.eq_ignore_ascii_case(&name)) {
            Some(l) => l.value = l.value.max(value),
            None => per_name.push(Load { name, value }),
        }
    }
    per_name
        .into_iter()
        .map(|l| Load { value: l.value.min(100.0), ..l })
        .reduce(|a, b| if b.value > a.value { b } else { a })
}

/// Programs that started in the last `STARTED_SECS`, from the Process
/// counter's "Elapsed Time" list (program, seconds it has run). The game,
/// Windows' own programs and repeats are left out; at most `MAX_STARTED`.
pub fn just_started(elapsed: &[(String, f64)], game: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (name, secs) in elapsed {
        if !secs.is_finite() || *secs < 0.0 || *secs > STARTED_SECS {
            continue;
        }
        let Some(name) = clean_process(name, game) else { continue };
        if crate::noise::is_windows_own(&name) || out.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(name);
        if out.len() == MAX_STARTED {
            break;
        }
    }
    out
}

/// Something odd in one snapshot: its kind, the program (for cpu and disk),
/// and the number behind it.
#[derive(Debug, Clone, PartialEq)]
struct Odd {
    kind: &'static str,
    name: String,
    value: f64,
    total: f64,
}

fn odd_things(prev: Option<&Snapshot>, s: &Snapshot) -> Vec<Odd> {
    let mut out = Vec::new();
    let odd = |kind, name: &str, value, total| Odd { kind, name: name.to_string(), value, total };
    if let Some(bits) = s.nv_reasons {
        if bits & NV_THERMAL != 0 {
            out.push(odd("heat", "", 0.0, 0.0));
        }
        if bits & (NV_POWER_CAP | NV_POWER_CABLE | NV_ON_BATTERY) != 0 {
            out.push(odd("power", "", 0.0, 0.0));
        }
    }
    if let Some(used) = s.vram_used_mb.filter(|v| v.is_finite() && *v >= 0.0) {
        match s.vram_total_mb.filter(|t| t.is_finite() && *t > 0.0) {
            Some(total) if used >= VRAM_FULL_SHARE * total => out.push(odd("vramFull", "", used, total)),
            _ => {}
        }
        if let Some(before) = prev.and_then(|p| p.vram_used_mb) {
            if used - before >= VRAM_JUMP_MB {
                out.push(odd("vramJump", "", used - before, 0.0));
            }
        }
    }
    if let Some(l) = &s.top_cpu {
        if l.value >= CPU_BUSY_PCT {
            out.push(odd("cpu", &l.name, l.value, 0.0));
        }
    }
    if let Some(l) = &s.top_disk {
        if l.value >= DISK_BUSY_MBS {
            out.push(odd("disk", &l.name, l.value, 0.0));
        }
    }
    if let Some(l) = &s.top_gpu {
        if l.value >= GPU_BUSY_PCT {
            out.push(odd("gpu", &l.name, l.value, 0.0));
        }
    }
    for name in s.started.iter().take(MAX_STARTED) {
        out.push(odd("started", name, 0.0, 0.0));
    }
    // Stored as how far below full speed, so the biggest number is the worst.
    if let Some(limit) = s.cpu_limit_pct.filter(|p| p.is_finite() && *p >= 0.0 && *p <= CPU_LIMIT_PCT) {
        out.push(odd("cpuLimit", "", 100.0 - limit, 0.0));
    }
    out
}

fn words(kind: &str, name: &str, value: f64, total: f64, n: usize, all: usize) -> (String, String) {
    let near = format!("near {n} of {all} hitches");
    match kind {
        "heat" => (
            "The graphics card slowed down for heat".into(),
            format!("Its driver reported a heat slowdown {near}. Clean the dust out and give the PC room to breathe."),
        ),
        "power" => (
            "The graphics card hit a power limit".into(),
            format!("Its driver reported a power slowdown {near}. On a laptop, plug in. On a desktop, check the card's power cables."),
        ),
        "vramFull" => (
            "Video memory was nearly full".into(),
            format!("{:.1} of {:.1} GB was in use {near}. Lower texture quality to free some.", value / 1024.0, total / 1024.0),
        ),
        "vramJump" => (
            "Video memory use jumped".into(),
            format!("It rose by up to {value:.0} MB in a second {near}, which usually means the game was loading new textures or a new area."),
        ),
        "gpu" => (
            format!("{name} used the graphics card"),
            format!("It used up to {value:.0}% of the graphics card {near}. Video in a browser, overlays and recording apps are common. TweakHawk never closes apps: close it yourself if you don't need it while you play."),
        ),
        "started" => (
            format!("{name} started"),
            format!("It started {near}. Updaters and launchers that open while you play often cause a one-off hitch."),
        ),
        "cpuLimit" => (
            "Windows held the CPU below full speed".into(),
            format!("The CPU was allowed only {:.0}% of its normal speed {near}. Heat or a power limit is the usual reason. On a laptop, plug in.", 100.0 - value),
        ),
        "cpu" => (
            format!("{name} was busy"),
            format!("It used up to {value:.0}% of the CPU {near}. TweakHawk never closes apps: close it yourself if you don't need it while you play."),
        ),
        _ => (
            format!("{name} was reading or writing"),
            format!("It read or wrote up to {value:.0} MB/s {near}. Updates, downloads and cloud sync are common causes."),
        ),
    }
}

/// Lines each hitch up with the snapshots within `WINDOW_SECS`. None when no
/// snapshot was taken.
pub fn autopsy(frames: &[Frame], snapshots: &[Snapshot]) -> Option<Autopsy> {
    if snapshots.is_empty() {
        return None;
    }
    let hits = hitches(frames);
    // Each snapshot's odd things, worked out once.
    let odd: Vec<(f64, Vec<Odd>)> = snapshots
        .iter()
        .enumerate()
        .map(|(i, s)| (s.at, odd_things(i.checked_sub(1).map(|j| &snapshots[j]), s)))
        .collect();

    // (kind, name) -> (hitches it lined up with, biggest value, its total)
    let mut found: Vec<(&'static str, String, usize, f64, f64)> = Vec::new();
    let mut lined_up = 0;
    for h in &hits {
        let mut seen: Vec<(&'static str, String)> = Vec::new();
        for (at, things) in &odd {
            if (at - h.at).abs() > WINDOW_SECS {
                continue;
            }
            for o in things {
                let key = (o.kind, o.name.clone());
                if seen.contains(&key) {
                    match found.iter_mut().find(|f| f.0 == o.kind && f.1 == o.name) {
                        Some(f) if o.value > f.3 => {
                            f.3 = o.value;
                            f.4 = o.total;
                        }
                        _ => {}
                    }
                    continue;
                }
                match found.iter_mut().find(|f| f.0 == o.kind && f.1 == o.name) {
                    Some(f) => {
                        f.2 += 1;
                        if o.value > f.3 {
                            f.3 = o.value;
                            f.4 = o.total;
                        }
                    }
                    None => found.push((o.kind, o.name.clone(), 1, o.value, o.total)),
                }
                seen.push(key);
            }
        }
        if !seen.is_empty() {
            lined_up += 1;
        }
    }
    // Most hitches first; ties keep the order they were first seen.
    found.sort_by_key(|f| std::cmp::Reverse(f.2));
    let findings = found
        .into_iter()
        .take(MAX_FINDINGS)
        .map(|(kind, name, n, value, total)| {
            let (title, detail) = words(kind, &name, value, total, n, hits.len());
            Finding { kind: kind.into(), title, detail, hitches: n }
        })
        .collect();
    Some(Autopsy { hitches: hits.len(), lined_up, findings, samples: snapshots.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 fps for `secs` seconds, with a 50 ms hitch at each second in `at`.
    fn frames(secs: usize, at: &[usize]) -> Vec<Frame> {
        let mut out = Vec::new();
        for s in 0..secs {
            for i in 0..60 {
                let hitch = at.contains(&s) && i == 30;
                out.push(Frame { ms: if hitch { 50.0 } else { 16.0 }, ..Frame::default() });
            }
        }
        out
    }

    fn snap(at: f64) -> Snapshot {
        Snapshot { at, vram_used_mb: Some(4000.0), vram_total_mb: Some(8192.0), nv_reasons: Some(0), ..Snapshot::default() }
    }

    #[test]
    fn hitches_use_the_same_median_as_the_results_screen() {
        // An even count with two halves: the Results screen's median is the
        // upper one (21 ms), so no frame is over twice it.
        let mut f: Vec<Frame> = (0..20).map(|_| Frame { ms: 10.0, ..Frame::default() }).collect();
        f.extend((0..20).map(|_| Frame { ms: 21.0, ..Frame::default() }));
        let times: Vec<f64> = f.iter().map(|x| x.ms).collect();
        let results = crate::fps::summarize(&times, "game").unwrap();
        assert_eq!(results.stutter_spikes, 0);
        assert_eq!(hitches(&f).len(), results.stutter_spikes);
    }

    #[test]
    fn finds_hitches_and_when_they_happened() {
        let f = frames(10, &[3, 7]);
        let h = hitches(&f);
        assert_eq!(h.len(), 2);
        assert!((h[0].at - 3.5).abs() < 0.1, "about halfway through second 3: {}", h[0].at);
        assert_eq!(h[0].ms, 50.0);
        assert!(hitches(&f[..20]).is_empty(), "too few frames to judge");
    }

    #[test]
    fn a_busy_program_near_a_hitch_is_named() {
        let f = frames(10, &[4]);
        let mut snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        snaps[3].top_cpu = Some(Load { name: "OneDrive".into(), value: 35.0 });
        // Far from the hitch: not counted.
        snaps[8].top_disk = Some(Load { name: "Steam".into(), value: 120.0 });
        let a = autopsy(&f, &snaps).unwrap();
        assert_eq!((a.hitches, a.lined_up, a.samples), (1, 1, 10));
        assert_eq!(a.findings.len(), 1);
        assert_eq!(a.findings[0].kind, "cpu");
        assert_eq!(a.findings[0].title, "OneDrive was busy");
        assert!(a.findings[0].detail.contains("35% of the CPU near 1 of 1 hitches"));
        assert!(a.findings[0].detail.contains("never closes apps"));
    }

    #[test]
    fn heat_vram_and_disk_are_counted_once_per_hitch() {
        let f = frames(10, &[2, 5, 8]);
        let mut snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        for s in snaps.iter_mut() {
            s.nv_reasons = Some(NV_THERMAL);
        }
        snaps[5].vram_used_mb = Some(7900.0);
        snaps[4].top_disk = Some(Load { name: "MsMpEng".into(), value: 80.0 });
        let a = autopsy(&f, &snaps).unwrap();
        assert_eq!(a.hitches, 3);
        assert_eq!(a.lined_up, 3);
        let heat = a.findings.iter().find(|x| x.kind == "heat").unwrap();
        assert_eq!(heat.hitches, 3, "three snapshots near each hitch still count once");
        assert_eq!(a.findings[0].kind, "heat", "most hitches first");
        let full = a.findings.iter().find(|x| x.kind == "vramFull").unwrap();
        assert!(full.detail.starts_with("7.7 of 8.0 GB"), "{}", full.detail);
        assert!(a.findings.iter().any(|x| x.kind == "vramJump"), "a 3.9 GB rise in a second");
        assert!(a.findings.iter().any(|x| x.kind == "disk" && x.title == "MsMpEng was reading or writing"));
    }

    #[test]
    fn nothing_odd_means_no_findings_and_no_snapshots_means_no_autopsy() {
        let f = frames(10, &[5]);
        let snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        let a = autopsy(&f, &snaps).unwrap();
        assert_eq!((a.hitches, a.lined_up), (1, 0));
        assert!(a.findings.is_empty());
        assert_eq!(autopsy(&f, &[]), None);
        let smooth = autopsy(&frames(10, &[]), &snaps).unwrap();
        assert_eq!(smooth.hitches, 0);
    }

    #[test]
    fn quiet_programs_and_small_numbers_are_left_out() {
        let f = frames(10, &[5]);
        let mut snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        snaps[4].top_cpu = Some(Load { name: "Discord".into(), value: CPU_BUSY_PCT - 1.0 });
        snaps[4].top_disk = Some(Load { name: "Steam".into(), value: DISK_BUSY_MBS - 1.0 });
        snaps[4].vram_used_mb = Some(4000.0 + VRAM_JUMP_MB - 1.0);
        snaps[4].vram_total_mb = None;
        assert!(autopsy(&f, &snaps).unwrap().findings.is_empty());
    }

    #[test]
    fn cleans_counter_names() {
        assert_eq!(clean_process("chrome#3", "cs2.exe").as_deref(), Some("chrome"));
        assert_eq!(clean_process("cs2", "cs2.exe"), None, "the game itself");
        assert_eq!(clean_process("CS2#1", "cs2.exe"), None);
        assert_eq!(clean_process("_Total", "g.exe"), None);
        assert_eq!(clean_process("Idle", "g.exe"), None);
        assert_eq!(clean_process("", "g.exe"), None);
    }

    #[test]
    fn at_most_five_findings() {
        let f = frames(10, &[1, 2, 3, 4, 5, 6, 7, 8]);
        let mut snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        for (i, s) in snaps.iter_mut().enumerate() {
            s.top_cpu = Some(Load { name: format!("app{i}"), value: 50.0 });
        }
        assert_eq!(autopsy(&f, &snaps).unwrap().findings.len(), MAX_FINDINGS);
    }

    #[test]
    fn a_program_on_the_graphics_card_is_named_and_added_up() {
        let engines = vec![
            ("pid_100_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 8.0),
            ("pid_101_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 7.0),
            ("pid_100_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode".to_string(), 40.0),
            ("pid_200_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 60.0),
            ("pid_300_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 30.0),
            ("pid_999_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 50.0),
        ];
        let pids = vec![
            ("chrome".to_string(), 100.0),
            ("chrome".to_string(), 101.0),
            ("cs2".to_string(), 200.0),
            ("dwm".to_string(), 300.0),
        ];
        let top = gpu_user(&engines, &pids, "cs2.exe").unwrap();
        assert_eq!(top.name, "chrome", "the game and dwm are left out, an unknown pid too");
        assert_eq!(top.value, 15.0, "two chrome processes, 3D only");
        assert_eq!(gpu_user(&engines[2..3], &pids, "cs2.exe"), None, "video decode alone doesn't count");
        // Two engines, or two graphics cards, each have their own 100%.
        let split = vec![
            ("pid_100_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 6.0),
            ("pid_100_luid_0x0_0x2_phys_0_eng_0_engtype_3D".to_string(), 6.0),
            ("pid_101_luid_0x0_0x1_phys_0_eng_1_engtype_3D".to_string(), 7.0),
        ];
        let top = gpu_user(&split, &pids, "cs2.exe").unwrap();
        assert_eq!(top.value, 7.0, "busiest engine, not 6 + 6 + 7");
        assert!(top.value < GPU_BUSY_PCT, "so it isn't called busy");
        let no_engine = vec![("pid_100_eng_0_engtype_3D".to_string(), 50.0)];
        assert_eq!(gpu_user(&no_engine, &pids, "g.exe"), None, "no engine id, no reading");
        assert_eq!(engine_pid_3d("pid_12_eng_0_engtype_3D"), Some(12));
        assert_eq!(engine_pid_3d("pid_x_engtype_3D"), None);
        assert_eq!(engine_pid_3d("pid_12345678901_engtype_3D"), None, "too long");
        assert_eq!(engine_pid_3d("luid_12_engtype_3D"), None);
    }

    #[test]
    fn new_programs_are_listed_once_without_windows_own() {
        let elapsed = vec![
            ("OneDriveStandaloneUpdater".to_string(), 0.4),
            ("OneDriveStandaloneUpdater".to_string(), 0.6),
            ("conhost".to_string(), 0.2),
            ("cs2".to_string(), 0.1),
            ("Discord".to_string(), 3600.0),
            ("weird".to_string(), f64::NAN),
            ("neg".to_string(), -1.0),
        ];
        assert_eq!(just_started(&elapsed, "cs2.exe"), vec!["OneDriveStandaloneUpdater".to_string()]);
        let many: Vec<(String, f64)> = (0..9).map(|i| (format!("app{i}"), 0.5)).collect();
        assert_eq!(just_started(&many, "g.exe").len(), MAX_STARTED);
    }

    #[test]
    fn gpu_users_new_programs_and_a_held_back_cpu_line_up_with_hitches() {
        let f = frames(10, &[4, 7]);
        let mut snaps: Vec<Snapshot> = (1..=10).map(|s| snap(s as f64)).collect();
        snaps[3].top_gpu = Some(Load { name: "obs64".into(), value: 22.0 });
        snaps[4].started = vec!["GoogleUpdate".into()];
        snaps[6].cpu_limit_pct = Some(55.0);
        snaps[7].cpu_limit_pct = Some(100.0);
        snaps[2].top_gpu = Some(Load { name: "quiet".into(), value: GPU_BUSY_PCT - 1.0 });
        let a = autopsy(&f, &snaps).unwrap();
        let gpu = a.findings.iter().find(|x| x.kind == "gpu").unwrap();
        assert_eq!(gpu.title, "obs64 used the graphics card");
        assert!(gpu.detail.contains("22% of the graphics card near 1 of 2 hitches"));
        let new = a.findings.iter().find(|x| x.kind == "started").unwrap();
        assert_eq!(new.title, "GoogleUpdate started");
        let cpu = a.findings.iter().find(|x| x.kind == "cpuLimit").unwrap();
        assert!(cpu.detail.contains("only 55% of its normal speed near 1 of 2 hitches"), "{}", cpu.detail);
        assert!(!a.findings.iter().any(|x| x.title.contains("quiet")));
        assert_eq!(a.lined_up, 2);
    }
}
