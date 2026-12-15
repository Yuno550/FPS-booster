//! What an fps test means, beyond the numbers: which part of the PC held the
//! fps back, whether the graphics card slowed itself down while it ran, and
//! what the PC was set to (preset, driver, fixes) so two tests can be told
//! apart later.
//!
//! Everything here only reads. The Windows side samples the card while
//! PresentMon records and hands the readings in.

use crate::autopsy::Autopsy;
use crate::backup::{Backup, POWER_ID};
use crate::fps::FpsResult;
use crate::paths::{DIRECTX_GLOBAL, DIRECTX_USER, PCIE_ASPM, USB_SELECTIVE_SUSPEND, WIFI_POWER_SAVING};
use crate::preview::{HAGS_OFF, HAGS_ON};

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
    /// Seconds Windows' "% Performance Limit" for the CPU was read. 0 = not
    /// read on this PC.
    pub cpu_limit_samples: u32,
    /// Seconds it was below `CPU_HELD_BELOW`.
    pub cpu_limited: u32,
    /// The lowest it went, in percent of the CPU's normal speed.
    pub cpu_limit_min: Option<f64>,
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

    /// Adds one reading of Windows' "% Performance Limit" for the CPU.
    pub fn add_cpu_limit(&mut self, pct: f64) {
        if !pct.is_finite() || !(0.0..=1000.0).contains(&pct) {
            return;
        }
        self.cpu_limit_samples += 1;
        self.cpu_limited += (pct < CPU_HELD_BELOW) as u32;
        self.cpu_limit_min = Some(self.cpu_limit_min.map_or(pct, |m| m.min(pct)));
    }

    /// A reason counts only when it showed for at least 3 seconds and at
    /// least a tenth of the test. Some cards report a heat slowdown in short
    /// blips even when they're cool, so one blip isn't enough.
    fn often(&self, seconds: u32) -> bool {
        self.nv_samples > 0 && seconds >= 3 && seconds * 10 >= self.nv_samples
    }
}

/// The CPU counts as held back below this share of its normal speed, in
/// percent. Windows reports 100 when nothing holds it back; a little room
/// is left for rounding.
pub const CPU_HELD_BELOW: f64 = 98.0;

/// The start of each fps test's own folder name:
/// TweakHawk-PresentMon-<process id>-<nanoseconds since 1970>.
pub const RUN_FOLDER_PREFIX: &str = "TweakHawk-PresentMon-";

/// A test folder left behind when TweakHawk was closed in the middle of a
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
    // Windows' own count, for any CPU. Same "often" rule as NVIDIA's: at
    // least 3 seconds and a tenth of the readings.
    if t.cpu_limit_samples > 0 {
        if t.cpu_limited >= 3 && t.cpu_limited * 10 >= t.cpu_limit_samples {
            let low = t.cpu_limit_min.map(|m| format!(" It went as low as {m:.0}% of its normal speed.")).unwrap_or_default();
            out.push(bad(format!(
                "Windows held the CPU below full speed for {} of {} seconds.{low} Heat, a power limit or a battery saving power plan usually causes this. On a laptop, plug in.",
                t.cpu_limited, t.cpu_limit_samples
            )));
        } else {
            out.push(note("Windows didn't hold the CPU below full speed during the test.".into()));
        }
    }
    if t.nv_samples == 0 {
        if let Some(h) = t.amd_hotspot_max {
            out.push(note(format!(
                "The hottest spot on the AMD card reached {h:.0} °C. AMD's driver doesn't say whether it slowed down, so TweakHawk can't tell."
            )));
        } else if let Some(c) = t.gpu_temp_max {
            out.push(note(format!("The graphics card's hottest reading was {c:.0} °C. Its driver doesn't report slowdowns to TweakHawk.")));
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
    // What reached the screen is what vsync holds to the refresh rate.
    let screen_fps = r.shown_fps.unwrap_or(r.avg_fps);
    if let (Some(v), Some(hz)) = (r.vsync_share, refresh_hz) {
        if v >= 0.5 && near(screen_fps, hz) {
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
    diag("unknown", "TweakHawk can't tell the limit", "PresentMon didn't record how busy the graphics card was. PresentMon 2.0 or newer records it.".into(), false)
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
    /// The fixes TweakHawk has applied and not undone, by id.
    pub fixes: Vec<String>,
    /// Windows' build and update number, like "26100.7623" (see winver.rs).
    /// Older tests have none.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub windows: Option<String>,
    /// The newest update Windows lists, like "KB5074109". Best effort.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub windows_kb: Option<String>,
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
    /// What lined up with the hitches. None on older tests.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub autopsy: Option<Autopsy>,
    /// What to try next for this PC and this limit.
    #[cfg_attr(feature = "serde", serde(default))]
    pub advice: Vec<String>,
}

/// What the PC is like, for advice that fits it. Read once after a test.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AdviceInputs {
    /// A laptop or gaming laptop.
    pub laptop: bool,
    pub on_battery: bool,
    /// An AMD Ryzen X3D chip with two parts (the 7950X3D kind).
    pub x3d: bool,
    /// The graphics card's lanes now and at most, when fewer are in use.
    pub narrow_pcie: Option<(u32, u32)>,
    /// One RAM stick.
    pub single_channel: bool,
    /// USB selective suspend is on (Windows can put USB devices to sleep).
    pub usb_suspend_on: bool,
}

/// What to try next, from the likely limit and what the PC is like. Advice
/// only: nothing here is changed, and no line promises an fps number.
pub fn advice(d: &Diagnosis, r: &FpsResult, pc: &AdviceInputs) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if pc.laptop && pc.on_battery {
        out.push("You were on battery, and laptops hold the CPU and graphics card back unplugged. Plug in and test again.".into());
    }
    match d.kind.as_str() {
        "cpu" => {
            if pc.x3d {
                out.push("Your Ryzen X3D chip puts games on its cache cores only with Windows' Balanced power plan and Game Bar on. Keep both on while you play.".into());
            }
            if pc.single_channel {
                out.push("You have one RAM stick. CPU-limited games often gain from a second matching stick (dual channel).".into());
            }
            if pc.laptop && !pc.on_battery {
                out.push("On a laptop, set Windows' power mode to Best performance while plugged in.".into());
            }
            out.push("Lower CPU-heavy game settings first: view distance, crowd and physics detail.".into());
        }
        "gpu" => {
            if let Some((w, max)) = pc.narrow_pcie {
                out.push(format!("The graphics card runs on x{w} of its x{max} lanes. Check it sits in the top slot all the way in. TweakHawk never changes this."));
            }
            out.push("Lower the resolution or graphics settings, or turn on DLSS, FSR or XeSS in the game.".into());
        }
        "vsync" => out.push("Turn vsync off in the game, then test again to see the PC's real limit.".into()),
        "cap" => out.push("Raise or remove the fps cap in the game or the driver, then test again.".into()),
        _ => {}
    }
    if let (Some("seen"), Some(rendered)) = (r.frame_gen.as_deref(), r.rendered_fps) {
        let floor = frame_gen_floor(r.frame_gen_type.as_deref());
        if rendered < floor {
            out.push(format!(
                "Frame generation was on, but the game made only {rendered:.0} fps itself. It works best from about {floor:.0} real fps; below that it adds input lag you can feel. Lower settings until the game makes {floor:.0} or more, or turn frame generation off."
            ));
        }
    }
    if r.frame_gen.as_deref() == Some("likely") {
        out.push("This test looks like frame generation was on, so its fps may count frames the game didn't make. Test once with it off to see the game's own fps.".into());
    }
    if r.fast_path_share.is_some_and(|s| s < 0.5) {
        out.push("Windows passed most frames through its slower composed path, which adds delay. Try the game's exclusive fullscreen, close overlays drawn on top of it, or turn on Windowed game optimizations, then test again.".into());
    }
    if pc.usb_suspend_on && r.stutter_spikes > 0 {
        out.push("If your mouse, keyboard or headset cuts out during games, the USB power saving fix can help.".into());
    }
    out
}

/// The real fps frame generation needs to feel right. AMD and NVIDIA say
/// about 60; Intel says XeFG works from about 40.
pub fn frame_gen_floor(kind: Option<&str>) -> f64 {
    if kind == Some("Intel XeFG") {
        40.0
    } else {
        60.0
    }
}

/// Keep or Revert: two tests of the same game, before and after a change.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct ProofInput {
    pub game: String,
    pub frames: usize,
    pub avg_fps: f64,
    pub low1_fps: f64,
    pub driver: Option<String>,
    /// From the test's FpsResult; see there. Older tests have none.
    #[cfg_attr(feature = "serde", serde(default))]
    pub frame_gen: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub rendered_fps: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub shown_low1_fps: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub input_lag_ms: Option<f64>,
    /// The test's Windows build ("26100.7623"). Older tests have none.
    #[cfg_attr(feature = "serde", serde(default))]
    pub windows: Option<String>,
}

/// Input lag this much worse (percent, and at least `LAG_WORSE_MS`) counts
/// against a frame generation change. Input lag varies more run to run than fps.
pub const LAG_WORSE_PCT: f64 = 10.0;
pub const LAG_WORSE_MS: f64 = 2.0;

/// The gain, in percent, that counts as real (two runs of the same game on
/// the same settings differ by about this much anyway).
pub const PROOF_GAIN_PCT: f64 = 3.0;
/// Fewer frames than this and the 1% low rests on too few frames.
pub const PROOF_MIN_FRAMES: usize = 2000;

/// "keep": B beat A by `PROOF_GAIN_PCT` or more on the average or the 1%
/// lows, and neither got that much worse. "revert": it didn't. "unfair":
/// the two tests can't be compared (another game or driver, too few frames,
/// frame generation seen in only one of them, or a Windows update between
/// them when both tests know their build).
///
/// With frame generation seen in both, the game's own (rendered) fps and the
/// on-screen 1% low stand in for the average and the 1% low when both tests
/// have them, and input lag that got clearly worse counts as worse.
pub fn proof(a: &ProofInput, b: &ProofInput) -> &'static str {
    let seen = |p: &ProofInput| p.frame_gen.as_deref() == Some("seen");
    if seen(a) != seen(b) {
        return "unfair";
    }
    if let (Some(x), Some(y)) = (&a.windows, &b.windows) {
        if x != y {
            return "unfair";
        }
    }
    if seen(a) {
        let both = |x: Option<f64>, y: Option<f64>, fx: f64, fy: f64| match (x, y) {
            (Some(x), Some(y)) => (x, y),
            _ => (fx, fy),
        };
        let (aa, ba) = both(a.rendered_fps, b.rendered_fps, a.avg_fps, b.avg_fps);
        let (al, bl) = both(a.shown_low1_fps, b.shown_low1_fps, a.low1_fps, b.low1_fps);
        let lag_worse = match (a.input_lag_ms, b.input_lag_ms) {
            (Some(x), Some(y)) if x > 0.0 => y - x >= LAG_WORSE_MS && (y - x) / x * 100.0 >= LAG_WORSE_PCT,
            _ => false,
        };
        let mut a2 = a.clone();
        let mut b2 = b.clone();
        (a2.avg_fps, b2.avg_fps, a2.low1_fps, b2.low1_fps) = (aa, ba, al, bl);
        (a2.frame_gen, b2.frame_gen) = (None, None);
        let v = proof(&a2, &b2);
        return if v == "keep" && lag_worse { "revert" } else { v };
    }
    let same_driver = match (&a.driver, &b.driver) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    };
    if !a.game.eq_ignore_ascii_case(&b.game) || !same_driver || a.frames.min(b.frames) < PROOF_MIN_FRAMES {
        return "unfair";
    }
    if !(a.avg_fps > 0.0 && a.low1_fps > 0.0 && b.avg_fps > 0.0 && b.low1_fps > 0.0) {
        return "unfair";
    }
    let change = |x: f64, y: f64| (y - x) / x * 100.0;
    let (avg, low) = (change(a.avg_fps, b.avg_fps), change(a.low1_fps, b.low1_fps));
    let gained = avg >= PROOF_GAIN_PCT || low >= PROOF_GAIN_PCT;
    let lost = avg <= -PROOF_GAIN_PCT || low <= -PROOF_GAIN_PCT;
    if gained && !lost {
        "keep"
    } else {
        "revert"
    }
}

/// The fixes Keep or Revert may put back, by id.
pub const REVERTABLE_FIXES: [&str; 28] = [
    "gamemode", "dvr", "vfx", "transparency", "bgapps", "widgets", "tips", "mouse", "hags", "windowed", "power", "usb-suspend", "wifi-power",
    "pcie-aspm", "ssd-trim", "fast-startup", "delivery-opt", "access-hotkeys", "copilot-off", "recall-off", "hibernate-off", "ultimate-plan",
    "usb-hub-power", "store-bg-deny", "browser-bg", "restart-apps", "screen-off-battery", "x3d-balanced",
];

/// Each fix TweakHawk has applied and not undone, with the backup entries
/// that belong to it. A fix counts when the backup holds the original of at
/// least one setting it changes.
pub fn fix_entries(backup: &Backup) -> Vec<(String, Vec<String>)> {
    let reg_ids = |id: &str, now: Option<u32>| -> Vec<String> {
        // With the administrator-only values, so reverting a fix applied as
        // administrator puts those back too.
        crate::preview::targets_for(id, false, now, true).iter().map(|t| crate::backup::registry_id(t.path, t.name)).collect()
    };
    let mut wanted: Vec<(&str, Vec<String>)> = Vec::new();
    for id in ["gamemode", "dvr", "vfx", "transparency", "bgapps", "widgets", "tips", "mouse", "fast-startup", "ssd-trim", "delivery-opt", "copilot-off", "recall-off", "restart-apps"] {
        let mut ids = reg_ids(id, None);
        // A backup from before Dec 5 may hold Settings' copy at its old place.
        if id == "delivery-opt" {
            ids.push(crate::backup::registry_id(crate::paths::DO_SETTINGS_OLD, "DownloadMode"));
        }
        wanted.push((id, ids));
    }
    // The shortcuts fix sets only the ones that were armed, so every place it may set.
    wanted.push(("access-hotkeys", crate::preview::hotkey_places().iter().map(|(p, n)| crate::backup::registry_id(p, n)).collect()));
    let mut hags = reg_ids("hags", Some(HAGS_ON));
    hags.extend(reg_ids("hags", Some(HAGS_OFF)));
    wanted.push(("hags", hags));
    wanted.push(("windowed", vec![crate::backup::registry_id(DIRECTX_USER, DIRECTX_GLOBAL)]));
    // These two only add values, so every place they may set.
    wanted.push(("store-bg-deny", crate::bloat::store_places().iter().map(|(p, n)| crate::backup::registry_id(p, n)).collect()));
    wanted.push(("browser-bg", crate::bloat::browser_places().iter().map(|(p, n)| crate::backup::registry_id(p, n)).collect()));

    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (id, ids) in wanted {
        let held: Vec<String> = backup
            .entries
            .iter()
            .filter(|e| ids.iter().any(|i| i.eq_ignore_ascii_case(&e.id)))
            .map(|e| e.id.clone())
            .collect();
        if !held.is_empty() {
            out.push((id.to_string(), held));
        }
    }
    let power: Vec<String> = backup
        .entries
        .iter()
        .filter(|e| e.id == POWER_ID || e.kind_of_entry == "PowerPlan")
        .map(|e| e.id.clone())
        .collect();
    if !power.is_empty() {
        out.push(("power".into(), power));
    }
    let usb: Vec<String> = backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "PowerSetting" && e.setting.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(USB_SELECTIVE_SUSPEND)))
        .map(|e| e.id.clone())
        .collect();
    if !usb.is_empty() {
        out.push(("usb-suspend".into(), usb));
    }
    let wifi: Vec<String> = backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "PowerSetting" && e.setting.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(WIFI_POWER_SAVING)))
        .map(|e| e.id.clone())
        .collect();
    if !wifi.is_empty() {
        out.push(("wifi-power".into(), wifi));
    }
    let pcie: Vec<String> = backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "PowerSetting" && e.setting.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(PCIE_ASPM)))
        .map(|e| e.id.clone())
        .collect();
    if !pcie.is_empty() {
        out.push(("pcie-aspm".into(), pcie));
    }
    let screen: Vec<String> = backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "PowerSettingDc" && e.setting.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(crate::paths::VIDEO_IDLE)))
        .map(|e| e.id.clone())
        .collect();
    if !screen.is_empty() {
        out.push(("screen-off-battery".into(), screen));
    }
    let hubs: Vec<String> = backup.entries.iter().filter(|e| e.kind_of_entry == "UsbHubPower").map(|e| e.id.clone()).collect();
    if !hubs.is_empty() {
        out.push(("usb-hub-power".into(), hubs));
    }
    if backup.entries.iter().any(|e| e.id == crate::backup::HIBERNATE_ID) {
        out.push(("hibernate-off".into(), vec![crate::backup::HIBERNATE_ID.to_string()]));
    }
    if backup.entries.iter().any(|e| e.id == crate::backup::PLAN_COPY_ID) {
        out.push(("ultimate-plan".into(), vec![crate::backup::PLAN_COPY_ID.to_string()]));
    }
    out
}

/// The fixes in effect, by id.
pub fn applied_fixes(backup: &Backup) -> Vec<String> {
    fix_entries(backup).into_iter().map(|(id, _)| id).collect()
}

/// The backup entries to put back to undo only these fixes. An entry that
/// another fix still in effect also uses is left alone, so reverting one fix
/// never undoes part of another.
pub fn entries_to_revert(backup: &Backup, fixes: &[String]) -> Vec<String> {
    let all = fix_entries(backup);
    let mut out: Vec<String> = Vec::new();
    for (id, entries) in &all {
        // x3d-balanced saves the same power plan entry as power.
        if !fixes.iter().any(|f| f == id || (id == "power" && f == "x3d-balanced")) {
            continue;
        }
        for e in entries {
            let shared = all.iter().any(|(other, es)| other != id && !fixes.contains(other) && es.contains(e));
            if !shared && !out.contains(e) {
                out.push(e.clone());
            }
        }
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

    #[test]
    fn a_cpu_held_below_full_speed_is_said_only_when_it_lasts() {
        let mut t = Throttle::default();
        for i in 0..60 {
            t.add_cpu_limit(if (10..20).contains(&i) { 62.4 } else { 100.0 });
        }
        t.add_cpu_limit(f64::NAN);
        t.add_cpu_limit(-5.0);
        assert_eq!((t.cpu_limit_samples, t.cpu_limited), (60, 10), "bad readings skipped");
        let n = throttle_notes(&t);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].level, "bad");
        assert!(n[0].text.contains("below full speed for 10 of 60 seconds") && n[0].text.contains("as low as 62%"), "{}", n[0].text);

        let mut blip = Throttle::default();
        for i in 0..60 {
            blip.add_cpu_limit(if i < 2 { 50.0 } else { 100.0 });
        }
        let n = throttle_notes(&blip);
        assert_eq!(n[0].level, "note");
        assert!(n[0].text.contains("didn't hold the CPU"));

        let mut round = Throttle::default();
        for _ in 0..30 {
            round.add_cpu_limit(99.0);
        }
        assert_eq!(round.cpu_limited, 0, "99% is rounding, not a limit");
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
        b.entries.push(Entry {
            id: crate::backup::power_setting_id("scheme", WIFI_POWER_SAVING),
            kind_of_entry: "PowerSetting".into(),
            setting: Some(WIFI_POWER_SAVING.into()),
            ..Default::default()
        });
        assert_eq!(applied_fixes(&b), ["gamemode", "hags", "windowed", "power", "usb-suspend", "wifi-power"]);
        // The on-battery screen entry is the screen-off fix, never Wi-Fi or USB.
        b.entries.push(Entry {
            id: crate::backup::power_setting_dc_id("scheme", VIDEO_IDLE),
            kind_of_entry: "PowerSettingDc".into(),
            setting: Some(VIDEO_IDLE.into()),
            ..Default::default()
        });
        assert_eq!(applied_fixes(&b), ["gamemode", "hags", "windowed", "power", "usb-suspend", "wifi-power", "screen-off-battery"]);
        // Tags never hold the PC's name.
        let tags = RunTags { preset: Some("maxfps".into()), driver: Some("32.0.15.6094".into()), fixes: applied_fixes(&b), ..Default::default() };
        assert!(!format!("{tags:?}").contains("PC\""));
    }

    /// Regression: closing TweakHawk during a test left its folder behind.
    #[test]
    fn only_our_old_test_folders_are_stale() {
        let hour = 3_600_000_000_000u128;
        let now = 100 * hour;
        let made = |ago: u128| format!("{RUN_FOLDER_PREFIX}1234-{}", now - ago);
        assert!(stale_run_folder(&made(2 * hour), now));
        assert!(!stale_run_folder(&made(10 * 60 * 1_000_000_000), now), "a test that may still run");
        assert!(!stale_run_folder("TweakHawk-PresentMon-1234-", now));
        assert!(!stale_run_folder("TweakHawk-PresentMon-12x4-1", now));
        assert!(!stale_run_folder("TweakHawk-PresentMon-1-2-3", now));
        assert!(!stale_run_folder("MyGame-1234-1", now), "not ours");
        assert!(!stale_run_folder(&made(2 * hour).to_lowercase(), now), "exact name only");
    }

    fn diag_of(kind: &str) -> Diagnosis {
        diag(kind, "", String::new(), false)
    }

    #[test]
    fn advice_fits_the_limit_and_the_pc() {
        let r = summarize(&uneven(), "g.exe").unwrap();
        let none = AdviceInputs::default();
        let cpu = advice(&diag_of("cpu"), &r, &AdviceInputs { x3d: true, single_channel: true, ..none.clone() });
        assert!(cpu.iter().any(|a| a.contains("X3D")) && cpu.iter().any(|a| a.contains("one RAM stick")));
        assert!(cpu.iter().all(|a| !a.contains("lanes")), "lanes are GPU advice");
        let gpu = advice(&diag_of("gpu"), &r, &AdviceInputs { narrow_pcie: Some((8, 16)), x3d: true, ..none.clone() });
        assert!(gpu[0].contains("x8 of its x16 lanes") && gpu[0].contains("never changes"));
        assert!(gpu.iter().all(|a| !a.contains("X3D")), "X3D is CPU advice");
        let battery = advice(&diag_of("gpu"), &r, &AdviceInputs { laptop: true, on_battery: true, ..none.clone() });
        assert!(battery[0].contains("Plug in"));
        assert!(advice(&diag_of("vsync"), &r, &none)[0].contains("vsync off"));
        assert!(advice(&diag_of("unknown"), &r, &none).is_empty());
        // USB advice only when the test had hitches.
        let usb = AdviceInputs { usb_suspend_on: true, ..none.clone() };
        assert_eq!(advice(&diag_of("unknown"), &r, &usb).is_empty(), r.stutter_spikes == 0);
        let smooth = summarize(&[16.0; 100], "g.exe").unwrap();
        assert!(advice(&diag_of("unknown"), &smooth, &usb).is_empty());
        // No fps numbers are promised.
        for line in cpu.iter().chain(&gpu) {
            assert!(!line.contains("% more") && !line.contains("fps more"), "{line}");
        }
    }

    fn proof_in(avg: f64, low: f64) -> ProofInput {
        ProofInput { game: "cs2.exe".into(), frames: 5000, avg_fps: avg, low1_fps: low, driver: Some("1".into()), frame_gen: None, rendered_fps: None, shown_low1_fps: None, input_lag_ms: None, windows: None }
    }

    fn fg(avg: f64, rendered: f64, low: f64, lag: Option<f64>) -> ProofInput {
        ProofInput { frame_gen: Some("seen".into()), rendered_fps: Some(rendered), shown_low1_fps: Some(low), input_lag_ms: lag, ..proof_in(avg, low) }
    }

    #[test]
    fn keep_or_revert_with_frame_gen() {
        // Frame generation in only one test: not a fair match, however big the jump.
        assert_eq!(proof(&proof_in(60.0, 40.0), &fg(118.0, 59.0, 80.0, None)), "unfair");
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, None), &proof_in(60.0, 40.0)), "unfair");
        // Both with it: the game's own fps decides, not the made-up frames.
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, None), &fg(130.0, 59.5, 80.0, None)), "revert", "only made-up frames went up");
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, None), &fg(124.0, 62.0, 80.0, None)), "keep");
        // A real gain, but input lag clearly worse.
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, Some(40.0)), &fg(124.0, 62.0, 80.0, Some(46.0))), "revert");
        // A small lag change is noise.
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, Some(40.0)), &fg(124.0, 62.0, 80.0, Some(41.5))), "keep");
        // "likely" is only a guess: the usual rule.
        let likely = |avg, low| ProofInput { frame_gen: Some("likely".into()), ..proof_in(avg, low) };
        assert_eq!(proof(&proof_in(100.0, 60.0), &likely(104.0, 60.0)), "keep");
    }

    #[test]
    fn a_windows_update_between_tests_is_unfair() {
        let on = |avg, low, w: Option<&str>| ProofInput { windows: w.map(String::from), ..proof_in(avg, low) };
        assert_eq!(proof(&on(100.0, 60.0, Some("26100.7623")), &on(110.0, 66.0, Some("26100.7840"))), "unfair");
        assert_eq!(proof(&on(100.0, 60.0, Some("26100.7623")), &on(110.0, 66.0, Some("26100.7623"))), "keep");
        // An older test without the build: judged as before.
        assert_eq!(proof(&on(100.0, 60.0, None), &on(110.0, 66.0, Some("26100.7840"))), "keep");
        assert_eq!(proof(&fg(118.0, 59.0, 80.0, None), &ProofInput { windows: Some("1".into()), ..fg(124.0, 62.0, 80.0, None) }), "keep");
        let mut a = fg(118.0, 59.0, 80.0, None);
        a.windows = Some("2".into());
        assert_eq!(proof(&a, &ProofInput { windows: Some("1".into()), ..fg(124.0, 62.0, 80.0, None) }), "unfair");
    }

    #[test]
    fn honest_fps_advice() {
        let none = AdviceInputs::default();
        let d = diag_of("unknown");
        let mut r = summarize(&[10.0; 300], "g.exe").unwrap();
        assert!(advice(&d, &r, &none).is_empty());
        r.frame_gen = Some("seen".into());
        r.rendered_fps = Some(45.0);
        let a = advice(&d, &r, &none);
        assert!(a[0].contains("only 45 fps") && a[0].contains("about 60"), "{a:?}");
        r.frame_gen_type = Some("Intel XeFG".into());
        assert!(advice(&d, &r, &none).is_empty(), "Intel says XeFG works from about 40");
        r.rendered_fps = Some(35.0);
        assert!(advice(&d, &r, &none)[0].contains("about 40"));
        r.rendered_fps = Some(75.0);
        r.frame_gen_type = None;
        assert!(advice(&d, &r, &none).is_empty());
        r.frame_gen = Some("likely".into());
        assert!(advice(&d, &r, &none)[0].contains("looks like frame generation"));
        r.frame_gen = None;
        r.fast_path_share = Some(0.2);
        assert!(advice(&d, &r, &none)[0].contains("composed path"));
        r.fast_path_share = Some(0.9);
        assert!(advice(&d, &r, &none).is_empty());
    }

    #[test]
    fn vsync_judged_on_what_reached_the_screen() {
        let t = Throttle::default();
        // 120 handed over (half made up), 60 shown with vsync on a 60 Hz screen.
        let mut r = result(Some(0.4), Some(0.9), &vec![1000.0 / 120.0; 600]);
        assert_ne!(diagnose(&r, &t, Some(60.0)).kind, "vsync");
        r.shown_fps = Some(60.0);
        assert_eq!(diagnose(&r, &t, Some(60.0)).kind, "vsync");
    }

    #[test]
    fn keep_or_revert() {
        let a = proof_in(100.0, 60.0);
        assert_eq!(proof(&a, &proof_in(103.0, 60.0)), "keep", "3% more on average");
        assert_eq!(proof(&a, &proof_in(100.0, 62.0)), "keep", "about 3% higher 1% lows");
        assert_eq!(proof(&a, &proof_in(102.0, 61.0)), "revert", "under 3% is noise");
        assert_eq!(proof(&a, &proof_in(110.0, 50.0)), "revert", "more fps but worse stutter");
        assert_eq!(proof(&a, &proof_in(90.0, 60.0)), "revert");
        let mut other = proof_in(120.0, 70.0);
        other.game = "valorant.exe".into();
        assert_eq!(proof(&a, &other), "unfair", "another game");
        let mut driver = proof_in(120.0, 70.0);
        driver.driver = Some("2".into());
        assert_eq!(proof(&a, &driver), "unfair", "another driver");
        let mut unknown = proof_in(120.0, 70.0);
        unknown.driver = None;
        assert_eq!(proof(&a, &unknown), "unfair", "driver not known");
        let mut few = proof_in(120.0, 70.0);
        few.frames = PROOF_MIN_FRAMES - 1;
        assert_eq!(proof(&a, &few), "unfair", "too few frames");
        assert_eq!(proof(&proof_in(0.0, 0.0), &proof_in(100.0, 60.0)), "unfair");
        let mut upper = proof_in(110.0, 60.0);
        upper.game = "CS2.EXE".into();
        assert_eq!(proof(&a, &upper), "keep", "game names match in any case");
    }

    #[test]
    fn revert_only_the_named_fixes() {
        use crate::paths::*;
        let mut b = Backup::new("PC");
        b.entries.push(reg_entry(GAMEBAR, "AutoGameModeEnabled"));
        b.entries.push(reg_entry(GRAPHICS, "HwSchMode"));
        b.entries.push(Entry { id: POWER_ID.into(), kind_of_entry: "PowerPlan".into(), ..Default::default() });
        let ids = entries_to_revert(&b, &["hags".into(), "power".into()]);
        assert_eq!(ids, [crate::backup::registry_id(GRAPHICS, "HwSchMode"), POWER_ID.to_string()]);
        assert!(entries_to_revert(&b, &["gamemode".into()]).iter().all(|i| i.contains("AutoGameModeEnabled")));
        assert!(entries_to_revert(&b, &["vfx".into()]).is_empty(), "not applied: nothing to put back");
        assert!(entries_to_revert(&b, &[]).is_empty());
        assert_eq!(entries_to_revert(&b, &["x3d-balanced".into()]), [POWER_ID.to_string()], "x3d-balanced shares the power plan entry");
        let fixes: Vec<String> = fix_entries(&b).into_iter().map(|(id, _)| id).collect();
        assert_eq!(fixes, applied_fixes(&b));
        assert!(fixes.iter().all(|f| REVERTABLE_FIXES.contains(&f.as_str())), "every fix in effect can be reverted");
    }

    #[test]
    fn revert_fast_startup_puts_back_only_its_one_value() {
        use crate::paths::*;
        let mut b = Backup::new("PC");
        b.entries.push(reg_entry(SESSION_POWER, "HiberbootEnabled"));
        b.entries.push(reg_entry(GAMEBAR, "AutoGameModeEnabled"));
        assert_eq!(entries_to_revert(&b, &["fast-startup".into()]), [crate::backup::registry_id(SESSION_POWER, "HiberbootEnabled")]);
        assert!(applied_fixes(&b).contains(&"fast-startup".to_string()));
        assert!(REVERTABLE_FIXES.contains(&"fast-startup"));
        let mut h = Backup::new("PC");
        h.record_hibernate();
        assert_eq!(entries_to_revert(&h, &["hibernate-off".into()]), [crate::backup::HIBERNATE_ID]);
        assert_eq!(applied_fixes(&h), ["hibernate-off"]);
        // Ultimate Performance has its own entry: reverting it leaves the
        // power fix's saved plan alone.
        let mut u = Backup::new("PC");
        u.record_power(crate::parse::BALANCED_GUID, "Balanced");
        u.record_plan_copy("aaaaaaaa-1111-2222-3333-444444444444", crate::parse::HIGH_PERF_GUID, "High performance");
        assert_eq!(entries_to_revert(&u, &["ultimate-plan".into()]), [crate::backup::PLAN_COPY_ID]);
        assert_eq!(applied_fixes(&u), ["power", "ultimate-plan"]);
    }

    #[test]
    fn revert_delivery_optimization_puts_back_its_values_only() {
        use crate::paths::*;
        // Only the machine-wide value was set (Settings' copy wasn't there).
        let mut b = Backup::new("PC");
        b.entries.push(reg_entry(DO_CONFIG, "DODownloadMode"));
        b.entries.push(reg_entry(SESSION_POWER, "HiberbootEnabled"));
        assert_eq!(entries_to_revert(&b, &["delivery-opt".into()]), [crate::backup::registry_id(DO_CONFIG, "DODownloadMode")]);
        assert!(applied_fixes(&b).contains(&"delivery-opt".to_string()));
        // Both were set: both go back, and nothing else does.
        b.entries.push(reg_entry(DO_SETTINGS, "DownloadMode"));
        let ids = entries_to_revert(&b, &["delivery-opt".into()]);
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert!(ids.iter().all(|i| i.contains("DeliveryOptimization")));
        assert!(ids.iter().any(|i| i.starts_with(r"reg|HKU:\S-1-5-20\")), "Settings' copy in the Network Service account: {ids:?}");
        // A backup from before Dec 5, with Settings' copy at the old place.
        b.entries.push(reg_entry(DO_SETTINGS_OLD, "DownloadMode"));
        assert_eq!(entries_to_revert(&b, &["delivery-opt".into()]).len(), 3);
        assert!(REVERTABLE_FIXES.contains(&"delivery-opt"));
    }

    #[test]
    fn revert_the_shortcuts_copilot_and_recall_fixes_puts_back_their_own_values() {
        use crate::paths::*;
        let mut b = Backup::new("PC");
        b.entries.push(reg_entry(ACCESS_STICKY, "Flags"));
        b.entries.push(reg_entry(ACCESS_TOGGLE, "Flags"));
        b.entries.push(reg_entry(COPILOT_POLICY_USER, "TurnOffWindowsCopilot"));
        b.entries.push(reg_entry(WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis"));
        b.entries.push(reg_entry(DO_CONFIG, "DODownloadMode"));
        let ids = entries_to_revert(&b, &["access-hotkeys".into()]);
        assert_eq!(ids, [crate::backup::registry_id(ACCESS_STICKY, "Flags"), crate::backup::registry_id(ACCESS_TOGGLE, "Flags")]);
        assert_eq!(entries_to_revert(&b, &["copilot-off".into()]), [crate::backup::registry_id(COPILOT_POLICY_USER, "TurnOffWindowsCopilot")]);
        assert_eq!(entries_to_revert(&b, &["recall-off".into()]), [crate::backup::registry_id(WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis")]);
        let applied = applied_fixes(&b);
        for id in ["access-hotkeys", "copilot-off", "recall-off", "delivery-opt"] {
            assert!(applied.contains(&id.to_string()), "{id}");
            assert!(REVERTABLE_FIXES.contains(&id));
        }
    }

    #[test]
    fn revert_widgets_includes_the_administrator_only_value() {
        use crate::paths::*;
        let mut b = Backup::new("PC");
        b.entries.push(reg_entry(EXPLORER_ADVANCED, "TaskbarDa"));
        b.entries.push(reg_entry(SEARCH, "BingSearchEnabled"));
        b.entries.push(reg_entry(EXPLORER_POLICY, "DisableSearchBoxSuggestions"));
        let ids = entries_to_revert(&b, &["widgets".into()]);
        assert_eq!(ids.len(), 3, "{ids:?}");
        assert!(ids.contains(&crate::backup::registry_id(EXPLORER_POLICY, "DisableSearchBoxSuggestions")));
        // The policy value alone still counts as the fix in effect.
        let mut only = Backup::new("PC");
        only.entries.push(reg_entry(EXPLORER_POLICY, "DisableSearchBoxSuggestions"));
        assert_eq!(applied_fixes(&only), ["widgets"]);
    }

    #[test]
    fn usb_hub_entries_are_their_own_fix() {
        let mut b = Backup::new("PC");
        assert!(b.record_usb_hub(r"USB\ROOT_HUB30\4&1_0", "Root"));
        assert!(b.record_usb_hub(r"USB\VID_05E3&PID_0610\HUB_0", "Hub"));
        assert_eq!(fix_entries(&b), [("usb-hub-power".to_string(), vec![r"usbhub|USB\ROOT_HUB30\4&1_0".to_string(), r"usbhub|USB\VID_05E3&PID_0610\HUB_0".to_string()])]);
        assert_eq!(entries_to_revert(&b, &["usb-hub-power".into()]).len(), 2);
        assert!(REVERTABLE_FIXES.contains(&"usb-hub-power"));
        assert_eq!(crate::history::saved_text(&b.undo_steps()[0]), "Ticked (Windows may turn it off)");
        // The recovery kit keeps a hub entry and drops one aimed elsewhere.
        let mut kit = b.clone();
        kit.entries[1].path = Some(r"HID\VID_046D&PID_C08B\7&1_0".into());
        let (out, skipped) = crate::recovery::checked_backup(&kit);
        assert_eq!((out.entries.len(), skipped), (1, 1));
    }
}
