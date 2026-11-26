//! What an fps test means, beyond the numbers: which part of the PC held the
//! fps back, whether the graphics card slowed itself down while it ran, and
//! what the PC was set to (preset, driver, fixes) so two tests can be told
//! apart later.
//!
//! Everything here only reads. The Windows side samples the card while
//! PresentMon records and hands the readings in.

use crate::backup::{Backup, POWER_ID};
use crate::fps::FpsResult;
use crate::paths::{DIRECTX_GLOBAL, DIRECTX_USER, USB_SELECTIVE_SUSPEND};
use crate::preview::{registry_targets, HAGS_OFF, HAGS_ON};

/// NVAPI_GPU_PERF_DECREASE bits, from NVIDIA's nvapi.h (R620 SDK).
pub const NV_THERMAL: u32 = 0x0000_0001;
pub const NV_POWER_CAP: u32 = 0x0000_0002;
pub const NV_ON_BATTERY: u32 = 0x0000_0004;
pub const NV_API_TRIGGERED: u32 = 0x0000_0008;
pub const NV_POWER_CABLE: u32 = 0x0000_0010;
pub const NV_UNKNOWN: u32 = 0x8000_0000;

/// What was seen, once a second, while the test ran.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub struct Throttle {
    /// Seconds the NVIDIA driver was asked. 0 = not an NVIDIA card, or NVAPI
    /// didn't answer.
    pub nv_samples: u32,
    /// Seconds it reported each slowdown reason.
    pub nv_thermal: u32,
    pub nv_power_cap: u32,
    pub nv_battery: u32,
    pub nv_power_cable: u32,
    /// The hottest hotspot reading AMD's driver gave, in °C.
    pub amd_hotspot_max: Option<f64>,
    /// The hottest graphics card reading Windows gave (as Task Manager shows).
    pub gpu_temp_max: Option<f64>,
    /// Windows' average graphics card use, in percent.
    pub gpu_use_avg: Option<f64>,
}

impl Throttle {
    /// Adds one NVIDIA reading.
    pub fn add_nvidia(&mut self, bits: u32) {
        self.nv_samples += 1;
        self.nv_thermal += (bits & NV_THERMAL != 0) as u32;
        self.nv_power_cap += (bits & NV_POWER_CAP != 0) as u32;
        self.nv_battery += (bits & NV_ON_BATTERY != 0) as u32;
        self.nv_power_cable += (bits & NV_POWER_CABLE != 0) as u32;
    }

    /// A reason counts only when it showed for at least 3 seconds and at
    /// least a tenth of the test. Some cards report a heat slowdown in short
    /// blips even when they're cool, so one blip isn't enough.
    fn often(&self, seconds: u32) -> bool {
        self.nv_samples > 0 && seconds >= 3 && seconds * 10 >= self.nv_samples
    }
}

/// The start of each fps test's own folder name:
/// FrameForge-PresentMon-<process id>-<nanoseconds since 1970>.
pub const RUN_FOLDER_PREFIX: &str = "FrameForge-PresentMon-";

/// A test folder left behind when FrameForge was closed in the middle of a
/// test: one of ours (by its exact name) made over an hour ago. A test runs
/// for 5 and a half minutes at most, so a running one is never this old.
pub fn stale_run_folder(name: &str, now_nanos: u128) -> bool {
    const HOUR: u128 = 3_600_000_000_000;
    let Some(rest) = name.strip_prefix(RUN_FOLDER_PREFIX) else { return false };
    let Some((pid, stamp)) = rest.split_once('-') else { return false };
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) || stamp.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    stamp.parse::<u128>().is_ok_and(|made| now_nanos.saturating_sub(made) > HOUR)
}

/// One line about slowdowns, or None when there's nothing to say.
/// `level`: "bad" for something to act on, "note" for something normal.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct ThrottleNote {
    pub level: String,
    pub text: String,
}

fn temp_text(t: &Throttle) -> String {
    match t.gpu_temp_max {
        Some(c) => format!(" The hottest reading was {c:.0} °C."),
        None => String::new(),
    }
}

/// What the readings during the test mean, in plain words. Only says what
/// the driver reported; never guesses a cause it didn't give.
pub fn throttle_notes(t: &Throttle) -> Vec<ThrottleNote> {
    let mut out = Vec::new();
    let of = |n: u32| format!("{n} of {} seconds", t.nv_samples);
    let bad = |text: String| ThrottleNote { level: "bad".into(), text };
    let note = |text: String| ThrottleNote { level: "note".into(), text };
    if t.often(t.nv_power_cable) {
        out.push(bad(format!(
            "The NVIDIA driver said the card wasn't getting enough power from its cables for {}. Check the power cables are pushed all the way in.",
            of(t.nv_power_cable)
        )));
    }
    if t.often(t.nv_thermal) {
        out.push(bad(format!(
            "The NVIDIA driver reported a heat slowdown for {}.{} Some cards report this in short blips even when cool, so compare with the temperature.",
            of(t.nv_thermal),
            temp_text(t)
        )));
    }
    if t.often(t.nv_battery) {
        out.push(bad(format!("The laptop ran on battery for {}, which holds the graphics card back. Plug it in for tests.", of(t.nv_battery))));
    }
    if t.often(t.nv_power_cap) {
        out.push(note(format!(
            "The card was at its power limit for {}. That's normal at full load: it caps the boost clock, it isn't a fault.",
            of(t.nv_power_cap)
        )));
    }
    if t.nv_samples > 0 && out.is_empty() {
        out.push(note(format!("The NVIDIA driver reported no heat or power slowdown during the test.{}", temp_text(t))));
    }
    if t.nv_samples == 0 {
        if let Some(h) = t.amd_hotspot_max {
            out.push(note(format!(
                "The hottest spot on the AMD card reached {h:.0} °C. AMD's driver doesn't say whether it slowed down, so FrameForge can't tell."
            )));
        } else if let Some(c) = t.gpu_temp_max {
            out.push(note(format!("The graphics card's hottest reading was {c:.0} °C. Its driver doesn't report slowdowns to FrameForge.")));
        }
    }
    out
}

/// Which part of the PC most likely held the fps back.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct Diagnosis {
    /// "gpu", "cpu", "vsync", "cap", "mixed" or "unknown".
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// True when it rests on Windows' GPU use, not PresentMon's per-frame times.
    pub rough: bool,
}

fn diag(kind: &str, title: &str, detail: String, rough: bool) -> Diagnosis {
    Diagnosis { kind: kind.into(), title: title.into(), detail, rough }
}

/// GPUBusy share at or above this: the card worked nearly the whole frame.
const GPU_BOUND: f64 = 0.85;
/// At or below this: the card waited for the CPU or the game a good part of each frame.
const CPU_BOUND: f64 = 0.75;
/// Frame times this steady (spread under 10% of the median) look like a limit.
const STEADY: f64 = 0.10;

/// Works out the most likely limit. `refresh_hz`: the main screen's refresh
/// rate, when known.
pub fn diagnose(r: &FpsResult, t: &Throttle, refresh_hz: Option<f64>) -> Diagnosis {
    let pct = |x: f64| format!("{:.0}%", x * 100.0);
    let near = |a: f64, b: f64| b > 0.0 && (a - b).abs() / b <= 0.03;
    // Vsync on for most frames, and the fps sits at the refresh rate.
    if let (Some(v), Some(hz)) = (r.vsync_share, refresh_hz) {
        if v >= 0.5 && near(r.avg_fps, hz) {
            return diag(
                "vsync",
                "Vsync is the limit",
                format!("The game ran at your screen's {hz:.0} Hz with vsync on, so the PC may have more to give. Turn vsync off in the game to test how fast it can go."),
                false,
            );
        }
    }
    if let Some(busy) = r.gpu_busy_share {
        if busy <= CPU_BOUND && r.spread < STEADY {
            return diag(
                "cap",
                "A frame limit is likely the limit",
                format!("Frame times were very even and the graphics card was busy only {} of each frame. That looks like an fps cap in the game or the driver.", pct(busy)),
                false,
            );
        }
        if busy >= GPU_BOUND {
            return diag(
                "gpu",
                "The graphics card is likely the limit",
                format!("It was busy {} of each frame. Lower graphics settings or resolution to get more fps.", pct(busy)),
                false,
            );
        }
        if busy <= CPU_BOUND {
            return diag(
                "cpu",
                "The CPU or the game is likely the limit",
                format!("The graphics card was busy only {} of each frame and waited the rest. Graphics settings won't help much; CPU-heavy settings (view distance, crowds) and background apps matter more.", pct(busy)),
                false,
            );
        }
        return diag(
            "mixed",
            "No clear limit",
            format!("The graphics card was busy {} of each frame, so both sides are close to their limit.", pct(busy)),
            false,
        );
    }
    // No GPUBusy column: Windows' GPU use is a rough stand-in.
    if let Some(u) = t.gpu_use_avg {
        if u >= 95.0 {
            return diag("gpu", "The graphics card is likely the limit", format!("Windows showed it {u:.0}% in use. This is a rough guess: a newer PresentMon gives a better answer."), true);
        }
        if u <= 70.0 && r.spread >= STEADY {
            return diag("cpu", "The CPU or the game is likely the limit", format!("Windows showed the graphics card only {u:.0}% in use. This is a rough guess: a newer PresentMon gives a better answer."), true);
        }
    }
    diag("unknown", "FrameForge can't tell the limit", "PresentMon didn't record how busy the graphics card was. PresentMon 2.0 or newer records it.".into(), false)
}

/// What the PC was set to during a test. No PC name, user name, path or
/// hardware id: only things that change fps.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub struct RunTags {
    /// The GPU preset in use ("maxfps", "balanced", "quality").
    pub preset: Option<String>,
    /// The graphics driver version, as Windows reports it.
    pub driver: Option<String>,
    /// The fixes FrameForge has applied and not undone, by id.
    pub fixes: Vec<String>,
}

/// One saved test: the numbers plus what they mean.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct TestRun {
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub result: FpsResult,
    pub diagnosis: Diagnosis,
    pub throttle: Throttle,
    pub throttle_notes: Vec<ThrottleNote>,
    pub tags: RunTags,
}

/// The fixes in effect, worked out from the backup: a fix counts when the
/// backup holds the original of at least one setting it changes.
pub fn applied_fixes(backup: &Backup) -> Vec<String> {
    let has = |id: &str| backup.entries.iter().any(|e| e.id.eq_ignore_ascii_case(id));
    let reg = |path: &str, name: &str| has(&crate::backup::registry_id(path, name));
    let mut out = Vec::new();
    for id in ["gamemode", "dvr", "vfx", "transparency", "bgapps", "widgets", "tips", "mouse"] {
        if registry_targets(id, false, None).iter().any(|t| reg(t.path, t.name)) {
            out.push(id.to_string());
        }
    }
    let hags = [Some(HAGS_ON), Some(HAGS_OFF)]
        .iter()
        .any(|now| registry_targets("hags", false, *now).iter().any(|t| reg(t.path, t.name)));
    if hags {
        out.push("hags".into());
    }
    if reg(DIRECTX_USER, DIRECTX_GLOBAL) {
        out.push("windowed".into());
    }
    if backup.entries.iter().any(|e| e.id == POWER_ID || e.kind_of_entry == "PowerPlan") {
        out.push("power".into());
    }
    let usb = backup
        .entries
        .iter()
        .any(|e| e.kind_of_entry == "PowerSetting" && e.setting.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(USB_SELECTIVE_SUSPEND)));
    if usb {
        out.push("usb-suspend".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::Entry;
    use crate::fps::summarize;

    fn result(busy: Option<f64>, vsync: Option<f64>, times: &[f64]) -> FpsResult {
        let mut r = summarize(times, "g.exe").unwrap();
        r.gpu_busy_share = busy;
        r.vsync_share = vsync;
        r
    }

    fn uneven() -> Vec<f64> {
        (0..300).map(|i| 8.0 + (i % 7) as f64).collect()
    }

    #[test]
    fn gpu_cpu_and_mixed() {
        let t = Throttle::default();
        assert_eq!(diagnose(&result(Some(0.95), None, &uneven()), &t, Some(144.0)).kind, "gpu");
        assert_eq!(diagnose(&result(Some(0.5), None, &uneven()), &t, Some(144.0)).kind, "cpu");
        assert_eq!(diagnose(&result(Some(0.8), None, &uneven()), &t, Some(144.0)).kind, "mixed");
        let d = diagnose(&result(Some(0.95), None, &uneven()), &t, None);
        assert!(d.detail.contains("95%") && !d.rough);
    }

    #[test]
    fn vsync_and_caps() {
        let t = Throttle::default();
        // 60 fps with vsync on a 60 Hz screen.
        let steady = vec![1000.0 / 60.0; 300];
        assert_eq!(diagnose(&result(Some(0.4), Some(0.9), &steady), &t, Some(60.0)).kind, "vsync");
        // Vsync on but far below the refresh rate: vsync isn't what holds it.
        assert_eq!(diagnose(&result(Some(0.95), Some(0.9), &uneven()), &t, Some(144.0)).kind, "gpu");
        // Even frames and an idle card, no vsync: a frame cap.
        assert_eq!(diagnose(&result(Some(0.4), Some(0.0), &steady), &t, Some(144.0)).kind, "cap");
        // Unknown refresh rate: vsync can't be judged, the cap still can.
        assert_eq!(diagnose(&result(Some(0.4), Some(1.0), &steady), &t, None).kind, "cap");
    }

    #[test]
    fn rough_guess_from_windows_and_unknown() {
        let mut t = Throttle { gpu_use_avg: Some(98.0), ..Default::default() };
        let d = diagnose(&result(None, None, &uneven()), &t, None);
        assert_eq!(d.kind, "gpu");
        assert!(d.rough);
        t.gpu_use_avg = Some(55.0);
        assert_eq!(diagnose(&result(None, None, &uneven()), &t, None).kind, "cpu");
        // A low GPU use with even frames could just be a cap: no guess.
        assert_eq!(diagnose(&result(None, None, &[10.0; 300]), &t, None).kind, "unknown");
        t.gpu_use_avg = Some(85.0);
        assert_eq!(diagnose(&result(None, None, &uneven()), &t, None).kind, "unknown");
        assert_eq!(diagnose(&result(None, None, &uneven()), &Throttle::default(), None).kind, "unknown");
    }

    #[test]
    fn throttle_needs_more_than_a_blip() {
        let mut t = Throttle::default();
        for i in 0..60 {
            // Two one-second heat blips, then the power limit for 20 seconds.
            let mut bits = if i == 5 || i == 40 { NV_THERMAL } else { 0 };
            if (30..50).contains(&i) {
                bits |= NV_POWER_CAP;
            }
            t.add_nvidia(bits);
        }
        t.gpu_temp_max = Some(71.0);
        let notes = throttle_notes(&t);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(notes[0].level, "note");
        assert!(notes[0].text.contains("power limit for 20 of 60 seconds"));

        let mut hot = Throttle::default();
        for _ in 0..60 {
            hot.add_nvidia(NV_THERMAL | NV_UNKNOWN);
        }
        hot.gpu_temp_max = Some(88.0);
        let notes = throttle_notes(&hot);
        assert_eq!(notes[0].level, "bad");
        assert!(notes[0].text.contains("heat slowdown for 60 of 60 seconds") && notes[0].text.contains("88 °C"));

        let mut cable = Throttle::default();
        for _ in 0..10 {
            cable.add_nvidia(NV_POWER_CABLE | NV_ON_BATTERY | NV_API_TRIGGERED);
        }
        let texts: Vec<String> = throttle_notes(&cable).into_iter().map(|n| n.text).collect();
        assert!(texts[0].contains("power from its cables") && texts[1].contains("battery"));

        let mut calm = Throttle::default();
        calm.add_nvidia(0);
        assert!(throttle_notes(&calm)[0].text.contains("no heat or power slowdown"));
    }

    #[test]
    fn amd_and_others_say_what_they_can() {
        let t = Throttle { amd_hotspot_max: Some(94.4), gpu_temp_max: Some(70.0), ..Default::default() };
        let n = throttle_notes(&t);
        assert!(n[0].text.contains("94 °C") && n[0].text.contains("can't tell"));
        let t = Throttle { gpu_temp_max: Some(65.0), ..Default::default() };
        assert!(throttle_notes(&t)[0].text.contains("65 °C"));
        assert!(throttle_notes(&Throttle::default()).is_empty());
    }

    fn reg_entry(path: &str, name: &str) -> Entry {
        Entry { id: crate::backup::registry_id(path, name), kind_of_entry: "Registry".into(), path: Some(path.into()), name: Some(name.into()), ..Default::default() }
    }

    #[test]
    fn fixes_from_the_backup() {
        use crate::paths::*;
        let mut b = Backup::new("PC");
        assert!(applied_fixes(&b).is_empty());
        b.entries.push(reg_entry(GAMEBAR, "AutoGameModeEnabled"));
        b.entries.push(reg_entry(GRAPHICS, "HwSchMode"));
        b.entries.push(reg_entry(DIRECTX_USER, DIRECTX_GLOBAL));
        // A game set to the graphics card is not the windowed-games fix.
        b.entries.push(reg_entry(DIRECTX_USER, r"C:\Games\a.exe"));
        b.entries.push(Entry { id: POWER_ID.into(), kind_of_entry: "PowerPlan".into(), ..Default::default() });
        b.entries.push(Entry {
            id: crate::backup::power_setting_id("scheme", USB_SELECTIVE_SUSPEND),
            kind_of_entry: "PowerSetting".into(),
            setting: Some(USB_SELECTIVE_SUSPEND.to_uppercase()),
            ..Default::default()
        });
        assert_eq!(applied_fixes(&b), ["gamemode", "hags", "windowed", "power", "usb-suspend"]);
        // Tags never hold the PC's name.
        let tags = RunTags { preset: Some("maxfps".into()), driver: Some("32.0.15.6094".into()), fixes: applied_fixes(&b) };
        assert!(!format!("{tags:?}").contains("PC\""));
    }

    /// Regression: closing FrameForge during a test left its folder behind.
    #[test]
    fn only_our_old_test_folders_are_stale() {
        let hour = 3_600_000_000_000u128;
        let now = 100 * hour;
        let made = |ago: u128| format!("{RUN_FOLDER_PREFIX}1234-{}", now - ago);
        assert!(stale_run_folder(&made(2 * hour), now));
        assert!(!stale_run_folder(&made(10 * 60 * 1_000_000_000), now), "a test that may still run");
        assert!(!stale_run_folder("FrameForge-PresentMon-1234-", now));
        assert!(!stale_run_folder("FrameForge-PresentMon-12x4-1", now));
        assert!(!stale_run_folder("FrameForge-PresentMon-1-2-3", now));
        assert!(!stale_run_folder("MyGame-1234-1", now), "not ours");
        assert!(!stale_run_folder(&made(2 * hour).to_lowercase(), now), "exact name only");
    }
}
