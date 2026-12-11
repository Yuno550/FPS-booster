//! The driver panel: the NVIDIA Control Panel and AMD Software settings that
//! matter most for fps, one at a time.
//!
//! The presets (gpu.rs) change a whole set at once. This panel shows each
//! setting with the value the driver holds right now, a few choices and the
//! one TweakHawk suggests, and lets you pick. Same rules as the presets:
//! the old value is saved before anything changes, every change is read back
//! from the driver, and Undo puts it all back.
//!
//! Every id and value comes from the vendor's own headers: NVIDIA's
//! NvApiDriverSettings.h and AMD's ADLX I3DSettings.h. Settings without a
//! documented value (like Low Latency Mode "Ultra") are left out.
//!
//! None of this calls Windows. `src/platform/windows/panel.rs` reads and
//! writes the driver and hands the readings to `rows`.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::gpu::{amd_vsync, frame_cap_for, nv, AmdSetting, Change, GpuCaps, Source, Vendor};

/// Where a setting lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Nvidia(u32),
    Amd(AmdSetting),
}

/// What one choice writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Nvidia(u32),
    Amd { on: bool, value: Option<i32> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: &'static str,
    pub label: String,
    pub value: Value,
}

/// One row of the panel, before the driver is read.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// Stable id for the UI and the commands, like "nv-power".
    pub key: &'static str,
    pub label: &'static str,
    pub why: String,
    pub source: Source,
    pub target: Target,
    pub choices: Vec<Choice>,
    /// The choice TweakHawk suggests for this PC.
    pub suggested: &'static str,
    /// NVIDIA only: what the driver uses when the global profile doesn't
    /// hold the setting at all.
    pub default: Option<u32>,
}

impl Setting {
    /// True when a preset can change this setting too.
    pub fn preset_managed(&self) -> bool {
        match self.target {
            Target::Nvidia(id) => nv::preset_managed(id),
            Target::Amd(a) => a.preset_managed(),
        }
    }

    pub fn choice(&self, id: &str) -> Option<&Choice> {
        self.choices.iter().find(|c| c.id == id)
    }

    /// The driver step for one choice.
    pub fn change(&self, choice: &Choice) -> Change {
        match (self.target, choice.value) {
            (Target::Nvidia(id), Value::Nvidia(value)) => Change::Nvidia { id, value },
            (Target::Amd(setting), Value::Amd { on, value }) => Change::Amd { setting, on, value },
            // Every choice is built next to its setting below, so this never mixes.
            (Target::Nvidia(id), _) => Change::Nvidia { id, value: 0 },
            (Target::Amd(setting), _) => Change::Amd {
                setting,
                on: false,
                value: None,
            },
        }
    }
}

/// What this PC needs to pick suggestions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PcFacts {
    /// Top refresh rate of the main screen, 0 if unknown.
    pub hz: u32,
    pub laptop: bool,
    pub low_end: bool,
}

/// Shader disk cache size, in MB (NVIDIA Profile Inspector shows the same
/// numbers as 10GB, 100GB and Unlimited).
pub const SHADER_100_GB: u32 = 100 * 1024;
pub const SHADER_UNLIMITED: u32 = nv::SHADER_CACHE_UNLIMITED;

fn c(id: &'static str, label: impl Into<String>, value: Value) -> Choice {
    Choice {
        id,
        label: label.into(),
        value,
    }
}

fn nvc(id: &'static str, label: impl Into<String>, value: u32) -> Choice {
    c(id, label, Value::Nvidia(value))
}

fn on_off(on_label: &str) -> Vec<Choice> {
    vec![
        c("off", "Off", Value::Amd { on: false, value: None }),
        c("on", on_label, Value::Amd { on: true, value: None }),
    ]
}

/// The panel for this GPU, in the order the rows show.
pub fn settings(gpu: &GpuCaps, pc: PcFacts) -> Vec<Setting> {
    match gpu.vendor {
        Vendor::Nvidia => nvidia(pc),
        Vendor::Amd => amd(gpu, pc),
        _ => vec![],
    }
}

fn nvidia(pc: PcFacts) -> Vec<Setting> {
    let cap = frame_cap_for(pc.hz);
    let mut out = vec![
        Setting {
            key: "nv-power",
            label: nv::name(nv::POWER_MODE),
            why: if pc.laptop {
                "Prefer maximum performance keeps the GPU's clocks up between frames. On a laptop it drains the battery and runs warmer, so Normal is the better pick unless you're plugged in.".into()
            } else {
                "Prefer maximum performance keeps the GPU's clocks up between frames, so fps doesn't dip when a scene gets busy. It uses more power, even on the desktop.".into()
            },
            source: Source::NvidiaControlPanelHelp,
            target: Target::Nvidia(nv::POWER_MODE),
            choices: vec![
                nvc("normal", "Normal", nv::POWER_OPTIMAL),
                nvc("max", "Prefer maximum performance", nv::POWER_PREFER_MAX),
            ],
            suggested: if pc.laptop { "normal" } else { "max" },
            default: Some(nv::POWER_OPTIMAL),
        },
        Setting {
            key: "nv-latency",
            label: nv::name(nv::LOW_LATENCY),
            why: "On keeps at most one frame waiting for the GPU, which cuts input lag when the GPU is the limit. Games with Reflex replace it, so it does no harm there.".into(),
            source: Source::NvidiaLatencyGuide,
            target: Target::Nvidia(nv::LOW_LATENCY),
            choices: vec![nvc("off", "Off", 0), nvc("on", "On", 1)],
            suggested: "on",
            default: Some(0),
        },
    ];

    let mut cap_choices = vec![nvc("off", "Off", 0)];
    if let Some(c) = cap {
        cap_choices.push(nvc("cap", format!("{c} fps"), c.min(nv::FRAME_CAP_MAX)));
    }
    out.push(Setting {
        key: "nv-cap",
        label: nv::name(nv::FRAME_CAP),
        why: match cap {
            Some(c) => format!("A cap at {c} fps, 3 under your screen's top rate, keeps G-SYNC on and stops frames piling up, which is lower lag than running into V-Sync. Off gives every frame the GPU can make."),
            None => "TweakHawk couldn't read your screen's refresh rate, so it doesn't suggest a cap.".into(),
        },
        source: Source::BlurBusters,
        target: Target::Nvidia(nv::FRAME_CAP),
        choices: cap_choices,
        suggested: if cap.is_some() { "cap" } else { "off" },
        default: Some(0),
    });

    out.extend([
        Setting {
            key: "nv-vsync",
            label: nv::name(nv::VSYNC),
            why: "Use the 3D application setting lets each game decide. Off is the fastest but can tear. On stops tearing and, with G-SYNC and a frame cap, adds very little lag.".into(),
            source: Source::BlurBusters,
            target: Target::Nvidia(nv::VSYNC),
            choices: vec![
                nvc("app", "Use the 3D application setting", nv::VSYNC_APP),
                nvc("off", "Off", nv::VSYNC_OFF),
                nvc("on", "On", nv::VSYNC_ON),
            ],
            suggested: "app",
            default: Some(nv::VSYNC_APP),
        },
        Setting {
            key: "nv-texture",
            label: nv::name(nv::TEXTURE_QUALITY),
            why: "High performance is the fastest way to filter textures. The fps gain is small, and so is the change in how it looks.".into(),
            source: Source::NvidiaControlPanelHelp,
            target: Target::Nvidia(nv::TEXTURE_QUALITY),
            choices: vec![
                nvc("perf", "High performance", nv::TEXTURE_HIGH_PERFORMANCE),
                nvc("quality", "Quality", nv::TEXTURE_QUALITY_DEFAULT),
                nvc("high", "High quality", nv::TEXTURE_HIGH_QUALITY),
            ],
            suggested: if pc.low_end { "perf" } else { "quality" },
            default: Some(nv::TEXTURE_QUALITY_DEFAULT),
        },
        Setting {
            key: "nv-refresh",
            label: nv::name(nv::REFRESH),
            why: "Highest available makes games run at your screen's top refresh rate instead of the one the game asks for, which is often 60 Hz.".into(),
            source: Source::NvidiaControlPanelHelp,
            target: Target::Nvidia(nv::REFRESH),
            choices: vec![
                nvc("app", "Application-controlled", nv::REFRESH_APP),
                nvc("highest", "Highest available", nv::REFRESH_HIGHEST),
            ],
            suggested: "highest",
            default: Some(nv::REFRESH_APP),
        },
        Setting {
            key: "nv-shader",
            label: nv::name(nv::SHADER_CACHE_SIZE),
            why: "Games keep the shaders they build here, so they don't build them again mid-match. A bigger cache means fewer stutters after a game or driver update. It only uses disk space as games fill it.".into(),
            source: Source::NvidiaControlPanelHelp,
            target: Target::Nvidia(nv::SHADER_CACHE_SIZE),
            choices: vec![nvc("100gb", "100 GB", SHADER_100_GB), nvc("unlimited", "Unlimited", SHADER_UNLIMITED)],
            suggested: "100gb",
            // The driver's own default is left as "Driver default": the header
            // doesn't say its unit, so TweakHawk never writes it.
            default: None,
        },
        Setting {
            key: "nv-threaded",
            label: nv::name(nv::THREADED),
            why: "Spreads the driver's work over more CPU cores in OpenGL games. Auto is right for nearly every game. Turn it off only for one game that stutters with it.".into(),
            source: Source::NvidiaControlPanelHelp,
            target: Target::Nvidia(nv::THREADED),
            choices: vec![
                nvc("auto", "Auto", nv::THREADED_AUTO),
                nvc("on", "On", nv::THREADED_ON),
                nvc("off", "Off", nv::THREADED_OFF),
            ],
            suggested: "auto",
            default: Some(nv::THREADED_AUTO),
        },
    ]);
    out
}

fn amd(gpu: &GpuCaps, pc: PcFacts) -> Vec<Setting> {
    let cap = frame_cap_for(pc.hz);
    let mut out = vec![Setting {
        key: "amd-chill",
        label: AmdSetting::Chill.name(),
        why: "Chill lowers fps while you stand still to save power. While it's on, AMD keeps Anti-Lag and Boost off.".into(),
        source: Source::AmdSoftwareHelp,
        target: Target::Amd(AmdSetting::Chill),
        choices: on_off("On"),
        suggested: "off",
        default: None,
    }];
    if gpu.anti_lag {
        out.push(Setting {
            key: "amd-antilag",
            label: AmdSetting::AntiLag.name(),
            why: "Stops the CPU from running ahead of the GPU, which cuts input lag when the GPU is busy.".into(),
            source: Source::AmdAntiLag,
            target: Target::Amd(AmdSetting::AntiLag),
            choices: on_off("On"),
            suggested: "on",
            default: None,
        });
    }
    out.push(Setting {
        key: "amd-boost",
        label: AmdSetting::Boost.name(),
        why: "Lowers the resolution only while you move fast, for more fps in the games that support it. The picture gets softer while it works.".into(),
        source: Source::AmdSoftwareHelp,
        target: Target::Amd(AmdSetting::Boost),
        choices: on_off("On"),
        suggested: if pc.low_end { "on" } else { "off" },
        default: None,
    });

    let mut cap_choices = vec![c("off", "Off", Value::Amd { on: false, value: None })];
    if let Some(fps) = cap {
        cap_choices.push(c(
            "cap",
            format!("{fps} fps"),
            Value::Amd {
                on: true,
                value: Some(fps as i32),
            },
        ));
    }
    out.push(Setting {
        key: "amd-cap",
        label: AmdSetting::FrameCap.name(),
        why: match cap {
            Some(fps) => format!("A cap at {fps} fps, 3 under your screen's top rate, keeps FreeSync on and the GPU cooler. Off gives every frame the GPU can make."),
            None => "TweakHawk couldn't read your screen's refresh rate, so it doesn't suggest a cap.".into(),
        },
        source: Source::BlurBusters,
        target: Target::Amd(AmdSetting::FrameCap),
        choices: cap_choices,
        suggested: if cap.is_some() { "cap" } else { "off" },
        default: None,
    });

    let mode = |m: i32| Value::Amd {
        on: m >= amd_vsync::ON_UNLESS_APP,
        value: Some(m),
    };
    out.extend([
        Setting {
            key: "amd-vsync",
            label: AmdSetting::VSync.name(),
            why: "Off, unless the game asks lets each game decide and defaults to the fastest. Always on stops tearing but adds lag.".into(),
            source: Source::AmdSoftwareHelp,
            target: Target::Amd(AmdSetting::VSync),
            choices: vec![
                c("offapp", "Off, unless the game asks", mode(amd_vsync::OFF_UNLESS_APP)),
                c("off", "Always off", mode(amd_vsync::ALWAYS_OFF)),
                c("onapp", "On, unless the game says no", mode(amd_vsync::ON_UNLESS_APP)),
                c("on", "Always on", mode(amd_vsync::ALWAYS_ON)),
            ],
            suggested: "offapp",
            default: None,
        },
        Setting {
            key: "amd-enhancedsync",
            label: AmdSetting::EnhancedSync.name(),
            why: "Cuts tearing with less lag than V-Sync when fps runs above your refresh rate, but it can stutter in some games. Leave it off unless you see tearing.".into(),
            source: Source::AmdSoftwareHelp,
            target: Target::Amd(AmdSetting::EnhancedSync),
            choices: on_off("On"),
            suggested: "off",
            default: None,
        },
        Setting {
            key: "amd-sharpening",
            label: AmdSetting::Sharpening.name(),
            why: "Makes a softer picture look crisper for almost no fps. Handy when a game upscales or Boost is on.".into(),
            source: Source::AmdSoftwareHelp,
            target: Target::Amd(AmdSetting::Sharpening),
            choices: on_off("On"),
            suggested: "off",
            default: None,
        },
    ]);
    out
}

/// What the driver holds right now for one setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// `existed` is false when the global profile doesn't hold it. `found` is
    /// true when the driver still gave a value (inherited from its base
    /// profile), which is then the one games get.
    Nvidia { existed: bool, found: bool, value: u32 },
    /// None = this GPU or driver doesn't have the setting.
    Amd(Option<(bool, Option<i32>)>),
    /// Reading failed. The UI says so instead of guessing.
    Failed,
}

/// One row as the UI shows it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PanelChoice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PanelRow {
    pub key: String,
    pub label: String,
    pub why: String,
    pub source: String,
    pub choices: Vec<PanelChoice>,
    pub suggested: String,
    /// The choice the driver holds now, if it matches one.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub now: Option<String>,
    /// The value now, in words, like "Off (driver default)" or "120 fps".
    pub now_text: String,
    /// TweakHawk changed it and holds the old value, so "Put back" works.
    pub changed: bool,
    /// False when this GPU or driver doesn't have the setting.
    pub supported: bool,
    /// A preset can change this one too, so changing it by hand means the
    /// preset isn't fully on any more.
    pub preset_managed: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DriverPanel {
    /// "NVIDIA Control Panel" or "AMD Software", empty when neither.
    pub app: String,
    pub rows: Vec<PanelRow>,
    /// Why the panel is empty or couldn't be read, in plain words.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub problem: String,
}

/// Plain words for a shader cache size in MB.
fn shader_text(mb: u32) -> String {
    match mb {
        SHADER_UNLIMITED => "Unlimited".into(),
        0 => "Disabled".into(),
        mb if mb >= 1024 && mb % 1024 == 0 => format!("{} GB", mb / 1024),
        mb => format!("{mb} MB"),
    }
}

/// Which choice the reading matches, and the value in words.
pub fn now(setting: &Setting, reading: Reading) -> (Option<&'static str>, String) {
    match (setting.target, reading) {
        (_, Reading::Failed) => (None, "Couldn't read it".into()),
        (Target::Nvidia(id), Reading::Nvidia { existed, found, value }) => {
            // An inherited value (found, not on the global profile) is real;
            // only a setting nobody set falls back to the known default.
            let effective = if existed || found { Some(value) } else { setting.default };
            let Some(v) = effective else {
                return (None, "Driver default".into());
            };
            let found = setting.choices.iter().find(|c| c.value == Value::Nvidia(v));
            let tail = if existed { "" } else { " (driver default)" };
            match found {
                Some(c) => (Some(c.id), format!("{}{tail}", c.label)),
                None if id == nv::FRAME_CAP => (None, format!("{v} fps")),
                None if id == nv::SHADER_CACHE_SIZE => (None, shader_text(v)),
                None => (None, "Something else (set in another app)".into()),
            }
        }
        (Target::Amd(_), Reading::Amd(None)) => (None, "Not on this card".into()),
        (Target::Amd(s), Reading::Amd(Some((on, value)))) => {
            let found = setting.choices.iter().find(|c| match c.value {
                Value::Amd { on: con, value: cv } => match s {
                    AmdSetting::VSync => cv == value,
                    AmdSetting::FrameCap => con == on && (!on || cap_close(cv, value)),
                    _ => con == on,
                },
                Value::Nvidia(_) => false,
            });
            match found {
                Some(c) => (Some(c.id), c.label.clone()),
                None if s == AmdSetting::FrameCap && on => (None, format!("{} fps", value.unwrap_or(0))),
                None => (None, "Something else".into()),
            }
        }
        _ => (None, "Couldn't read it".into()),
    }
}

/// Builds the rows the UI shows. `readings` and `changed` follow `settings`'
/// order.
pub fn rows(settings: &[Setting], readings: &[Reading], changed: &[bool]) -> Vec<PanelRow> {
    settings
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let reading = readings.get(i).copied().unwrap_or(Reading::Failed);
            let (id, text) = now(s, reading);
            PanelRow {
                key: s.key.into(),
                label: s.label.into(),
                why: s.why.clone(),
                source: s.source.label().into(),
                choices: s
                    .choices
                    .iter()
                    .map(|c| PanelChoice {
                        id: c.id.into(),
                        label: c.label.clone(),
                    })
                    .collect(),
                suggested: s.suggested.into(),
                now: id.map(String::from),
                now_text: text,
                changed: changed.get(i).copied().unwrap_or(false),
                supported: !matches!(reading, Reading::Amd(None)),
                preset_managed: s.preset_managed(),
            }
        })
        .collect()
}

/// True when a written value reads back as the same choice. AMD may round a
/// frame cap to what the card allows, and that still counts.
pub fn took(setting: &Setting, choice: &Choice, reading: Reading) -> bool {
    match (choice.value, reading) {
        (Value::Nvidia(v), Reading::Nvidia { existed, value, .. }) => existed && value == v,
        (Value::Amd { on, value }, Reading::Amd(Some((now_on, now_value)))) => match setting.target {
            Target::Amd(AmdSetting::VSync) => now_value == value,
            // The cap itself has to match too (allowing for rounding), or a
            // write that didn't land over an older cap would count as done.
            Target::Amd(AmdSetting::FrameCap) => now_on == on && (!on || cap_close(value, now_value)),
            _ => now_on == on,
        },
        _ => false,
    }
}

/// Two AMD frame caps count as the same when they are within 2 fps, since
/// the driver may round a cap to what the card allows.
fn cap_close(a: Option<i32>, b: Option<i32>) -> bool {
    match (a, b) {
        // abs_diff: odd driver values can't overflow.
        (Some(a), Some(b)) => a.abs_diff(b) <= 2,
        (None, None) => true,
        _ => false,
    }
}

/// Finds a setting by its key.
pub fn find<'a>(settings: &'a [Setting], key: &str) -> Option<&'a Setting> {
    settings.iter().find(|s| s.key == key)
}

#[cfg(test)]
mod tests {

    #[test]
    fn amd_vsync_words_match_the_presets() {
        let gpu = detect("AMD Radeon RX 7800 XT");
        let rows = settings(&gpu, pc(144));
        let row = find(&rows, "amd-vsync").unwrap();
        for (preset, id) in [(crate::gpu::Preset::Balanced, "offapp"), (crate::gpu::Preset::Quality, "onapp")] {
            let plan = crate::gpu::plan(preset, &gpu, None);
            let shown = plan.auto.iter().find(|i| i.label == crate::gpu::AmdSetting::VSync.name()).unwrap();
            assert_eq!(shown.value, row.choice(id).unwrap().label, "{id}");
        }
    }

    #[test]
    fn frame_caps_compare_without_overflow() {
        assert!(cap_close(Some(144), Some(142)));
        assert!(!cap_close(Some(144), Some(141)));
        assert!(!cap_close(Some(i32::MIN), Some(i32::MAX)));
        assert!(!cap_close(Some(i32::MAX), Some(i32::MIN)));
        assert!(cap_close(None, None) && !cap_close(Some(1), None));
    }

    #[test]
    fn preset_preview_keys_match_panel_rows() {
        for name in ["NVIDIA GeForce RTX 4070", "AMD Radeon RX 7800 XT"] {
            for s in settings(&detect(name), pc(144)) {
                let ch = s.change(&s.choices[0]);
                assert_eq!(crate::gpu::panel_key(&ch), Some(s.key), "{}", s.key);
            }
        }
    }

    use super::*;
    use crate::gpu::detect;

    fn pc(hz: u32) -> PcFacts {
        PcFacts { hz, ..Default::default() }
    }

    #[test]
    fn nvidia_rows_and_suggestions() {
        let s = settings(&detect("NVIDIA GeForce RTX 4070"), pc(144));
        let keys: Vec<&str> = s.iter().map(|s| s.key).collect();
        assert_eq!(
            keys,
            [
                "nv-power",
                "nv-latency",
                "nv-cap",
                "nv-vsync",
                "nv-texture",
                "nv-refresh",
                "nv-shader",
                "nv-threaded"
            ]
        );
        let cap = find(&s, "nv-cap").unwrap();
        assert_eq!(cap.suggested, "cap");
        assert_eq!(cap.choice("cap").unwrap().value, Value::Nvidia(141));
        assert_eq!(find(&s, "nv-power").unwrap().suggested, "max");
        // Every suggestion is one of its own choices, and every key is unique.
        for x in &s {
            assert!(x.choice(x.suggested).is_some(), "{}", x.key);
        }
        let mut sorted = keys.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len());
    }

    #[test]
    fn laptops_and_unknown_screens() {
        let s = settings(
            &detect("NVIDIA GeForce RTX 4060 Laptop GPU"),
            PcFacts {
                hz: 0,
                laptop: true,
                low_end: false,
            },
        );
        assert_eq!(find(&s, "nv-power").unwrap().suggested, "normal");
        let cap = find(&s, "nv-cap").unwrap();
        assert_eq!(cap.suggested, "off");
        assert_eq!(cap.choices.len(), 1, "no cap to offer without a refresh rate");
    }

    #[test]
    fn amd_rows() {
        let s = settings(&detect("AMD Radeon RX 7800 XT"), pc(165));
        let keys: Vec<&str> = s.iter().map(|s| s.key).collect();
        assert_eq!(
            keys,
            [
                "amd-chill",
                "amd-antilag",
                "amd-boost",
                "amd-cap",
                "amd-vsync",
                "amd-enhancedsync",
                "amd-sharpening"
            ]
        );
        assert_eq!(
            find(&s, "amd-cap").unwrap().choice("cap").unwrap().value,
            Value::Amd {
                on: true,
                value: Some(162)
            }
        );
        for x in &s {
            assert!(x.choice(x.suggested).is_some(), "{}", x.key);
        }
        assert!(settings(&detect("Intel(R) UHD Graphics 770"), pc(60)).is_empty());
    }

    #[test]
    fn reading_the_driver() {
        let s = settings(&detect("NVIDIA GeForce RTX 3060"), pc(144));
        let power = find(&s, "nv-power").unwrap();
        assert_eq!(
            now(
                power,
                Reading::Nvidia {
                    existed: false,
                    found: false,
                    value: 0
                }
            ),
            (Some("normal"), "Normal (driver default)".into())
        );
        assert_eq!(
            now(
                power,
                Reading::Nvidia {
                    existed: true,
                    found: true,
                    value: 1
                }
            ),
            (Some("max"), "Prefer maximum performance".into())
        );
        assert_eq!(
            now(
                power,
                Reading::Nvidia {
                    existed: true,
                    found: true,
                    value: 3
                }
            )
            .0,
            None
        );
        let cap = find(&s, "nv-cap").unwrap();
        assert_eq!(
            now(
                cap,
                Reading::Nvidia {
                    existed: true,
                    found: true,
                    value: 117
                }
            ),
            (None, "117 fps".into())
        );
        let shader = find(&s, "nv-shader").unwrap();
        assert_eq!(
            now(
                shader,
                Reading::Nvidia {
                    existed: false,
                    found: false,
                    value: 0
                }
            ),
            (None, "Driver default".into())
        );
        assert_eq!(
            now(
                shader,
                Reading::Nvidia {
                    existed: true,
                    found: true,
                    value: 10240
                }
            ),
            (None, "10 GB".into())
        );
        assert_eq!(
            now(
                shader,
                Reading::Nvidia {
                    existed: true,
                    found: true,
                    value: SHADER_UNLIMITED
                }
            )
            .0,
            Some("unlimited")
        );
        // Inherited from the driver's base profile: shown as it is, not as the default.
        assert_eq!(
            now(
                power,
                Reading::Nvidia {
                    existed: false,
                    found: true,
                    value: 1
                }
            ),
            (Some("max"), "Prefer maximum performance (driver default)".into())
        );
        assert_eq!(now(power, Reading::Failed).1, "Couldn't read it");
    }

    #[test]
    fn reading_amd() {
        let s = settings(&detect("AMD Radeon RX 6600"), pc(144));
        let vsync = find(&s, "amd-vsync").unwrap();
        assert_eq!(now(vsync, Reading::Amd(Some((false, Some(1))))).0, Some("offapp"));
        assert_eq!(now(vsync, Reading::Amd(Some((true, Some(3))))).0, Some("on"));
        let cap = find(&s, "amd-cap").unwrap();
        assert_eq!(now(cap, Reading::Amd(Some((false, Some(60))))).0, Some("off"));
        assert_eq!(now(cap, Reading::Amd(Some((true, Some(141))))).0, Some("cap"));
        assert_eq!(now(cap, Reading::Amd(Some((true, Some(90))))), (None, "90 fps".into()));
        let boost = find(&s, "amd-boost").unwrap();
        assert_eq!(now(boost, Reading::Amd(None)).1, "Not on this card");
        let r = rows(&s, &[Reading::Amd(None)], &[true]);
        assert!(!r[0].supported && r[0].changed);
        assert!(!r[1].changed, "missing readings count as failed, not changed");
        assert!(r[0].preset_managed);
        assert!(!find(&s, "amd-enhancedsync").unwrap().preset_managed());
        assert_eq!(r[1].now_text, "Couldn't read it");
    }

    #[test]
    fn read_back() {
        let s = settings(&detect("NVIDIA GeForce RTX 3060"), pc(144));
        let latency = find(&s, "nv-latency").unwrap();
        let on = latency.choice("on").unwrap();
        assert!(took(
            latency,
            on,
            Reading::Nvidia {
                existed: true,
                found: true,
                value: 1
            }
        ));
        assert!(!took(
            latency,
            on,
            Reading::Nvidia {
                existed: false,
                found: false,
                value: 1
            }
        ));
        assert!(!took(latency, on, Reading::Failed));
        assert_eq!(
            latency.change(on),
            Change::Nvidia {
                id: nv::LOW_LATENCY,
                value: 1
            }
        );

        let a = settings(&detect("AMD Radeon RX 6600"), pc(144));
        let cap = find(&a, "amd-cap").unwrap();
        let pick = cap.choice("cap").unwrap();
        // AMD rounding the cap still counts.
        assert!(took(cap, pick, Reading::Amd(Some((true, Some(140))))));
        // An older cap still in place means the new one didn't land.
        assert!(!took(cap, pick, Reading::Amd(Some((true, Some(60))))));
        // A rounded cap still shows as the choice that was picked.
        assert_eq!(now(cap, Reading::Amd(Some((true, Some(140))))).0, Some(pick.id));
        assert!(!took(cap, pick, Reading::Amd(None)));
    }
}
