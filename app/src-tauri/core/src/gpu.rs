//! GPU presets: Most fps, Balanced and Best looks.
//!
//! What this file does, in order:
//! 1. `detect` reads the GPU's name ("NVIDIA GeForce RTX 4070") and works
//!    out the maker, the generation and which features it has (Reflex, DLSS,
//!    Frame Generation, Anti-Lag...).
//! 2. `plan` turns a preset plus that GPU into two lists: driver settings
//!    TweakHawk changes for you, and settings you change inside each game
//!    (no app can reach those).
//! 3. `recommend` picks the preset the scan suggests.
//!
//! Every value here comes from a source we read (see `Source`). Nothing is a
//! forum guess. Settings without a clear, documented effect are left alone.
//!
//! None of this calls Windows. `src/platform/windows/presets.rs` does the
//! changing and keeps a backup so Undo puts every old value back.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::model::{DisplayReading, Readings};

// ---------------------------------------------------------------------------
// Which GPU is this?
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

/// What the scan knows about the main GPU.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuCaps {
    pub vendor: Vendor,
    pub name: String,
    /// NVIDIA: 9 = GTX 900, 10 = GTX 10, 16 = GTX 16, 20 = RTX 20 ... 50 = RTX 50.
    /// AMD: 400, 500, 5000, 6000, 7000, 9000 (the RX series).
    /// 0 = couldn't tell (workstation cards, odd names, built-in graphics).
    pub generation: u32,
    /// Built into the CPU, not a separate card.
    pub integrated: bool,
    pub reflex: bool,
    pub dlss: bool,
    pub frame_gen: bool,
    pub multi_frame_gen: bool,
    pub anti_lag: bool,
    pub anti_lag_2: bool,
    pub afmf: bool,
    pub hypr_rx: bool,
}

/// True for Intel Arc cards: the A series (A310 to A770, A370M laptop cards),
/// B570 and B580, and Arc Pro. Core Ultra chips call their built-in graphics
/// "Arc Graphics", "Arc 130V", "Arc 140V" or "Arc 140T", and Core Ultra
/// series 3 calls it "Arc B370" or "Arc B390", so those are built in.
/// Takes the name in capitals. Used by the GPU presets, the PC type and the
/// Resizable BAR advice, so all three agree.
pub fn intel_arc_card(upper: &str) -> bool {
    let Some(at) = upper.find("ARC") else { return false };
    let rest = upper[at + 3..].trim_start_matches("(TM)").trim_start();
    if rest.starts_with("PRO") {
        return true;
    }
    let mut chars = rest.chars();
    match (chars.next(), chars.next()) {
        (Some('A'), Some(d)) if d.is_ascii_digit() => true,
        // B370 and B390 are built in; B570, B580 and up are cards.
        (Some('B'), Some(d)) if d.is_ascii_digit() => d >= '5',
        _ => false,
    }
}

/// Radeon 7x0M, 8x0M or 80x0S built-in graphics, as Windows names them.
fn amd_new_apu(upper: &str) -> bool {
    let b = upper.as_bytes();
    b.windows(4).any(|w| {
        w[0].is_ascii_digit()
            && w[1].is_ascii_digit()
            && w[2].is_ascii_digit()
            && w[3] == b'M'
            && matches!(w[0], b'7' | b'8')
            && w[2] == b'0'
    }) || b
        .windows(5)
        .any(|w| w[0] == b'8' && w[1..4].iter().all(u8::is_ascii_digit) && w[4] == b'S')
}

/// First run of digits right after `word` in `name`, like 4070 after "RTX ".
fn number_after(name: &str, word: &str) -> Option<u32> {
    let at = name.find(word)? + word.len();
    let digits: String = name[at..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Works out maker, generation and features from the name Windows gives.
pub fn detect(name: &str) -> GpuCaps {
    let upper = name.to_uppercase();
    let mut caps = GpuCaps {
        vendor: Vendor::Other,
        name: name.to_string(),
        generation: 0,
        integrated: false,
        reflex: false,
        dlss: false,
        frame_gen: false,
        multi_frame_gen: false,
        anti_lag: false,
        anti_lag_2: false,
        afmf: false,
        hypr_rx: false,
    };

    if upper.contains("NVIDIA") || upper.contains("GEFORCE") {
        caps.vendor = Vendor::Nvidia;
        let model = number_after(&upper, "RTX")
            .or_else(|| number_after(&upper, "GTX"))
            .or_else(|| number_after(&upper, "GT "));
        // 970 -> 9, 1060 -> 10, 1660 -> 16, 4070 -> 40.
        caps.generation = match model {
            Some(n) if (100..1000).contains(&n) => n / 100,
            Some(n) if (1000..10000).contains(&n) => n / 100,
            _ => 0,
        };
        // RTX A4000 and friends have no number right after "RTX". Quadro and
        // the "RTX 5000 Ada" style workstation cards reuse GeForce numbers
        // for other chips, so claim nothing for them.
        if upper.contains("QUADRO") || upper.contains(" ADA") || upper.contains("TESLA") {
            caps.generation = 0;
        }
        let g = caps.generation;
        // Reflex: GTX 900 and newer (NVIDIA Reflex page).
        caps.reflex = g >= 9;
        caps.dlss = g >= 20;
        caps.frame_gen = g >= 40;
        caps.multi_frame_gen = g >= 50;
    } else if upper.contains("AMD") || upper.contains("RADEON") {
        caps.vendor = Vendor::Amd;
        let model = number_after(&upper, "RX");
        caps.generation = match model {
            Some(n) if (400..1000).contains(&n) => n / 100 * 100,
            Some(n) if (1000..10000).contains(&n) => n / 1000 * 1000,
            _ => 0,
        };
        // "Vega 8" or "RX Vega 11" is the graphics inside a Ryzen chip.
        // "RX Vega 56" and "64" are cards.
        let apu_vega = matches!(number_after(&upper, "VEGA"), Some(n) if n < 20);
        if upper.contains("RX VEGA") && !apu_vega {
            caps.generation = 500; // Same feature level as RX 500 for our purposes.
        }
        // Older cards like the R9 390 or HD 7970 have no "RX" but aren't
        // built in. "Radeon R7 Graphics" is the built-in kind.
        let old_card = [" R9 ", " R7 ", " R5 ", " HD "].iter().any(|w| upper.contains(w)) && !upper.contains("GRAPHICS");
        caps.integrated = apu_vega || (model.is_none() && !upper.contains("RX VEGA") && !upper.contains("PRO") && !old_card);
        // Radeon 700M and 800M (RDNA 3 and newer) and the 8000S chips are
        // built-in but get AFMF and HYPR-RX (AMD's AFMF and HYPR-RX pages).
        let new_apu = caps.integrated && amd_new_apu(&upper);
        let g = caps.generation;
        // Anti-Lag: RX 400 and newer, and Ryzen APUs (AMD Anti-Lag page).
        caps.anti_lag = g >= 400 || caps.integrated;
        // Anti-Lag 2: RX 5000 (RDNA 1) and newer, only in games that build it in.
        caps.anti_lag_2 = g >= 5000;
        // AFMF: RX 6000 and newer. HYPR-RX: RX 7000 and newer.
        caps.afmf = g >= 6000 || new_apu;
        caps.hypr_rx = g >= 7000 || new_apu;
    } else if upper.contains("INTEL") {
        caps.vendor = Vendor::Intel;
        caps.integrated = !intel_arc_card(&upper);
    }
    caps
}

impl GpuCaps {
    /// Feature names for the UI, like ["Reflex", "DLSS", "Frame Generation"].
    pub fn feature_names(&self) -> Vec<String> {
        let list = [
            (self.reflex, "Reflex"),
            (self.dlss, "DLSS"),
            (self.frame_gen && !self.multi_frame_gen, "Frame Generation"),
            (self.multi_frame_gen, "Multi Frame Generation"),
            (self.anti_lag, "Anti-Lag"),
            (self.anti_lag_2, "Anti-Lag 2"),
            (self.afmf, "AFMF"),
            (self.hypr_rx, "HYPR-RX"),
        ];
        list.iter().filter(|(on, _)| *on).map(|(_, n)| n.to_string()).collect()
    }
}

// ---------------------------------------------------------------------------
// Presets
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    MaxFps,
    Balanced,
    Quality,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::MaxFps, Preset::Balanced, Preset::Quality];

    pub fn id(self) -> &'static str {
        match self {
            Preset::MaxFps => "maxfps",
            Preset::Balanced => "balanced",
            Preset::Quality => "quality",
        }
    }

    pub fn from_id(id: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::MaxFps => "Most fps",
            Preset::Balanced => "Balanced",
            Preset::Quality => "Best looks",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Preset::MaxFps => "Lowest latency and the most frames. For shooters and slower PCs. Some tearing is possible.",
            Preset::Balanced => "Low latency with a frame cap just under your refresh rate. Smooth, cooler and quieter.",
            Preset::Quality => "Sharper textures and no tearing. For single-player games. A little more latency.",
        }
    }
}

/// Where a recommendation comes from. Shown under each setting in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    NvidiaLatencyGuide,
    NvidiaControlPanelHelp,
    BlurBusters,
    AmdAntiLag,
    AmdSoftwareHelp,
    AmdFluidMotionFrames,
    IntelGraphicsHelp,
    Microsoft,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::NvidiaLatencyGuide => "NVIDIA system latency guide",
            Source::NvidiaControlPanelHelp => "NVIDIA Control Panel help",
            Source::BlurBusters => "Blur Busters G-SYNC 101",
            Source::AmdAntiLag => "AMD Anti-Lag pages",
            Source::AmdSoftwareHelp => "AMD Software: Adrenalin help",
            Source::AmdFluidMotionFrames => "AMD Fluid Motion Frames page",
            Source::IntelGraphicsHelp => "Intel graphics gaming support",
            Source::Microsoft => "Microsoft support",
        }
    }
}

/// One line in a preset card: "Low Latency Mode: On".
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PlanItem {
    pub label: String,
    pub value: String,
    pub why: String,
    pub source: String,
    /// The driver panel row for the same setting (like "nv-power"), so the
    /// preview can show what it is now. None for the screen and in-game lines.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub key: Option<String>,
    /// Where the setting lives, for "What will this change?".
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub place: Option<String>,
}

fn item(label: &str, value: impl Into<String>, why: &str, source: Source) -> PlanItem {
    PlanItem {
        label: label.into(),
        value: value.into(),
        why: why.into(),
        source: source.label().into(),
        key: None,
        place: None,
    }
}

/// The driver panel's key for a driver step (see `driver_panel::settings`).
pub fn panel_key(change: &Change) -> Option<&'static str> {
    match change {
        Change::Nvidia { id, .. } => match *id {
            nv::POWER_MODE => Some("nv-power"),
            nv::LOW_LATENCY => Some("nv-latency"),
            nv::FRAME_CAP => Some("nv-cap"),
            nv::VSYNC => Some("nv-vsync"),
            nv::TEXTURE_QUALITY => Some("nv-texture"),
            nv::REFRESH => Some("nv-refresh"),
            nv::SHADER_CACHE_SIZE => Some("nv-shader"),
            nv::THREADED => Some("nv-threaded"),
            _ => None,
        },
        Change::Amd { setting, .. } => Some(match setting {
            AmdSetting::Chill => "amd-chill",
            AmdSetting::AntiLag => "amd-antilag",
            AmdSetting::Boost => "amd-boost",
            AmdSetting::FrameCap => "amd-cap",
            AmdSetting::VSync => "amd-vsync",
            AmdSetting::EnhancedSync => "amd-enhancedsync",
            AmdSetting::Sharpening => "amd-sharpening",
        }),
        Change::Refresh { .. } => None,
    }
}

/// Fills `key` and `place` on each line TweakHawk sets, from its step.
fn mark(p: &mut Plan) {
    let (Some(it), Some(ch)) = (p.auto.last_mut(), p.changes.last()) else { return };
    it.key = panel_key(ch).map(Into::into);
    it.place = Some(match ch {
        Change::Nvidia { id, .. } => format!("NVIDIA driver, global profile (setting 0x{id:08X})"),
        Change::Amd { .. } => "AMD Software: Adrenalin Edition, global graphics".into(),
        Change::Refresh { device, .. } => format!("Windows display settings ({device})"),
    });
}

// --- NVIDIA driver settings (ids from NVIDIA's public NvApiDriverSettings.h)

pub mod nv {
    pub const POWER_MODE: u32 = 0x1057_EB71;
    pub const POWER_OPTIMAL: u32 = 5;
    pub const POWER_PREFER_MAX: u32 = 1;

    /// "Max pre-rendered frames". 1 = Low Latency Mode "On". 0 = app decides.
    pub const LOW_LATENCY: u32 = 0x007B_A09E;

    pub const TEXTURE_QUALITY: u32 = 0x00CE_2691;
    pub const TEXTURE_HIGH_QUALITY: u32 = 0xFFFF_FFF6;
    pub const TEXTURE_QUALITY_DEFAULT: u32 = 0;
    pub const TEXTURE_HIGH_PERFORMANCE: u32 = 0x14;

    pub const VSYNC: u32 = 0x00A8_79CF;
    pub const VSYNC_APP: u32 = 0x6092_5292;
    pub const VSYNC_OFF: u32 = 0x0841_6747;
    pub const VSYNC_ON: u32 = 0x4781_4940;

    /// Max Frame Rate. 0 = no cap. The driver takes 0 to 1023.
    pub const FRAME_CAP: u32 = 0x1083_5002;
    pub const FRAME_CAP_MAX: u32 = 0x3FF;

    /// Preferred refresh rate. 1 = highest available.
    pub const REFRESH: u32 = 0x0064_B541;
    pub const REFRESH_APP: u32 = 0;
    pub const REFRESH_HIGHEST: u32 = 1;

    /// Shader Cache Size (PS_SHADERDISKCACHE_MAX_SIZE). Only the driver panel
    /// changes it, never a preset.
    pub const SHADER_CACHE_SIZE: u32 = 0x00AC_8497;
    pub const SHADER_CACHE_UNLIMITED: u32 = 0xFFFF_FFFF;

    /// Threaded optimization (OGL_THREAD_CONTROL). 0 = Auto. Panel only.
    pub const THREADED: u32 = 0x20C1_221E;
    pub const THREADED_AUTO: u32 = 0;
    pub const THREADED_ON: u32 = 1;
    pub const THREADED_OFF: u32 = 2;

    /// True for the settings a preset can change. Switching presets puts the
    /// old preset's leftovers back, but never touches the panel-only ones.
    pub fn preset_managed(id: u32) -> bool {
        matches!(id, POWER_MODE | LOW_LATENCY | TEXTURE_QUALITY | VSYNC | FRAME_CAP | REFRESH)
    }

    /// True for every setting TweakHawk ever changes, presets and driver
    /// panel both. Undo writes nothing else, whatever gpu-backup.json says.
    pub fn frameforge_changes(id: u32) -> bool {
        preset_managed(id) || matches!(id, SHADER_CACHE_SIZE | THREADED)
    }

    /// Plain name for the UI and the Undo list.
    pub fn name(id: u32) -> &'static str {
        match id {
            POWER_MODE => "Power management mode",
            LOW_LATENCY => "Low Latency Mode",
            TEXTURE_QUALITY => "Texture filtering quality",
            VSYNC => "Vertical sync",
            FRAME_CAP => "Max Frame Rate",
            REFRESH => "Preferred refresh rate",
            SHADER_CACHE_SIZE => "Shader Cache Size",
            THREADED => "Threaded optimization",
            _ => "NVIDIA setting",
        }
    }
}

// --- AMD settings (ADLX 3D settings)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AmdSetting {
    AntiLag,
    Chill,
    Boost,
    /// "Wait for Vertical Refresh".
    VSync,
    /// "Frame Rate Target Control".
    FrameCap,
    Sharpening,
    /// Only the driver panel changes it, never a preset.
    EnhancedSync,
}

impl AmdSetting {
    /// True for the settings a preset can change (see `nv::preset_managed`).
    pub fn preset_managed(self) -> bool {
        self != AmdSetting::EnhancedSync
    }

    pub fn name(self) -> &'static str {
        match self {
            AmdSetting::AntiLag => "Radeon Anti-Lag",
            AmdSetting::Chill => "Radeon Chill",
            AmdSetting::Boost => "Radeon Boost",
            AmdSetting::VSync => "Wait for Vertical Refresh",
            AmdSetting::FrameCap => "Frame Rate Target Control",
            AmdSetting::Sharpening => "Radeon Image Sharpening",
            AmdSetting::EnhancedSync => "Radeon Enhanced Sync",
        }
    }
}

/// ADLX "Wait for Vertical Refresh" modes.
pub mod amd_vsync {
    pub const ALWAYS_OFF: i32 = 0;
    pub const OFF_UNLESS_APP: i32 = 1;
    pub const ON_UNLESS_APP: i32 = 2;
    pub const ALWAYS_ON: i32 = 3;
}

/// One change TweakHawk makes. The Windows side turns each into a driver call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Nvidia {
        id: u32,
        value: u32,
    },
    /// `value`: VSync mode, or the fps for the frame cap. `on` for the rest.
    Amd {
        setting: AmdSetting,
        on: bool,
        value: Option<i32>,
    },
    /// Windows display refresh rate (Settings > Display > Advanced display).
    Refresh {
        device: String,
        hz: u32,
    },
}

/// Everything one preset does on this PC.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub preset: Preset,
    /// What TweakHawk sets, as shown to the person.
    pub auto: Vec<PlanItem>,
    /// What only the game can set.
    pub in_game: Vec<PlanItem>,
    /// The same as `auto`, as machine steps.
    pub changes: Vec<Change>,
}

/// Blur Busters: cap at least 3 fps under the refresh rate so G-SYNC or
/// FreeSync stays on (57 at 60 Hz, 141 at 144 Hz).
pub fn frame_cap_for(hz: u32) -> Option<u32> {
    if hz < 30 {
        None
    } else {
        Some(hz - 3)
    }
}

/// One display mode Windows offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub bits: u32,
    pub hz: u32,
    pub interlaced: bool,
}

/// The top refresh rate at the size and color depth the screen uses now.
/// We never change the resolution, only the rate, and skip interlaced modes
/// (an old TV format that looks worse).
pub fn top_refresh_rate(modes: &[DisplayMode], now: &DisplayMode) -> u32 {
    modes
        .iter()
        .filter(|m| m.width == now.width && m.height == now.height && m.bits == now.bits && !m.interlaced)
        .map(|m| m.hz)
        .max()
        .unwrap_or(now.hz)
        .max(now.hz)
}

/// True when the screen runs clearly below its top rate. 59 vs 60 Hz is the
/// same rate written two ways (59.94 Hz), so small gaps don't count.
pub fn refresh_is_low(d: &DisplayReading) -> bool {
    d.current_hz > 0 && d.max_hz >= d.current_hz + 5
}

/// The display the presets look at: the main one.
pub fn main_display(displays: &[DisplayReading]) -> Option<&DisplayReading> {
    displays.iter().find(|d| d.primary).or(displays.first())
}

/// Builds the plan for one preset on this GPU and screen.
pub fn plan(preset: Preset, gpu: &GpuCaps, display: Option<&DisplayReading>) -> Plan {
    let mut p = Plan {
        preset,
        auto: vec![],
        in_game: vec![],
        changes: vec![],
    };
    let max_hz = display.map(|d| d.max_hz.max(d.current_hz)).unwrap_or(0);
    let cap = frame_cap_for(max_hz);

    // Windows refresh rate first: the most common miss, and it applies to every GPU.
    if let Some(d) = display {
        if refresh_is_low(d) {
            p.auto.push(item(
                "Screen refresh rate",
                format!("{} Hz (now {} Hz)", d.max_hz, d.current_hz),
                "Your screen can show more frames than Windows is sending it.",
                Source::NvidiaLatencyGuide,
            ));
            p.changes.push(Change::Refresh {
                device: d.device.clone(),
                hz: d.max_hz,
            });
            mark(&mut p);
        }
    }

    match gpu.vendor {
        Vendor::Nvidia => nvidia_plan(&mut p, gpu, cap),
        Vendor::Amd => amd_plan(&mut p, gpu, cap),
        _ => {}
    }
    common_in_game(&mut p, gpu);
    p
}

fn nv(p: &mut Plan, id: u32, value: u32, shown: impl Into<String>, why: &str, source: Source) {
    p.auto.push(item(nv::name(id), shown, why, source));
    p.changes.push(Change::Nvidia { id, value });
    mark(p);
}

fn nvidia_plan(p: &mut Plan, gpu: &GpuCaps, cap: Option<u32>) {
    use Preset::*;
    let preset = p.preset;

    if preset == MaxFps {
        nv(
            p,
            nv::POWER_MODE,
            nv::POWER_PREFER_MAX,
            "Prefer maximum performance",
            "Keeps GPU clocks up instead of dropping them between frames. Uses more power, even on the desktop.",
            Source::NvidiaControlPanelHelp,
        );
    }

    let (ll, ll_text) = match preset {
        Quality => (0, "Off (the game decides)"),
        _ => (1, "On"),
    };
    let ll_why = if preset == Quality {
        "Left to the game, so Frame Generation and Reflex work as designed."
    } else {
        "Keeps at most one frame waiting for the GPU, which cuts lag when the GPU is busy. Games with Reflex replace this automatically."
    };
    nv(p, nv::LOW_LATENCY, ll, ll_text, ll_why, Source::NvidiaLatencyGuide);

    let (tq, tq_text, tq_why) = match preset {
        MaxFps => (
            nv::TEXTURE_HIGH_PERFORMANCE,
            "High performance",
            "The fastest texture setting. The difference is small but free.",
        ),
        Balanced => (nv::TEXTURE_QUALITY_DEFAULT, "Quality", "NVIDIA's default, a good middle."),
        Quality => (
            nv::TEXTURE_HIGH_QUALITY,
            "High quality",
            "The sharpest textures, for a small fps cost.",
        ),
    };
    nv(p, nv::TEXTURE_QUALITY, tq, tq_text, tq_why, Source::NvidiaControlPanelHelp);

    let (vs, vs_text, vs_why) = match preset {
        MaxFps => (
            nv::VSYNC_OFF,
            "Off",
            "V-Sync makes frames wait for the screen. Off is fastest, but you may see tearing.",
        ),
        Balanced => (
            nv::VSYNC_APP,
            "Use the 3D application setting",
            "Each game decides. The frame cap below stops most tearing on G-SYNC screens.",
        ),
        Quality => (
            nv::VSYNC_ON,
            "On",
            "No tearing. With G-SYNC, driver V-Sync on and in-game V-Sync off is the setup Blur Busters measured as best.",
        ),
    };
    nv(p, nv::VSYNC, vs, vs_text, vs_why, Source::BlurBusters);

    match (preset, cap) {
        (Balanced, Some(c)) => nv(
            p,
            nv::FRAME_CAP,
            c.min(nv::FRAME_CAP_MAX),
            format!("{c} fps"),
            "3 under your refresh rate, so G-SYNC never switches off and the GPU never piles up frames.",
            Source::BlurBusters,
        ),
        (MaxFps, _) => nv(
            p,
            nv::FRAME_CAP,
            0,
            "No cap",
            "Every frame the GPU can make. Turn on Reflex in the game to keep latency low.",
            Source::NvidiaLatencyGuide,
        ),
        _ => {}
    }

    nv(
        p,
        nv::REFRESH,
        nv::REFRESH_HIGHEST,
        "Highest available",
        "Games run at your screen's top refresh rate, not 60 Hz.",
        Source::NvidiaControlPanelHelp,
    );

    // In-game settings.
    if gpu.reflex {
        let value = if preset == MaxFps { "On + Boost" } else { "On" };
        let why = if preset == MaxFps {
            "The biggest latency cut you can get. Boost also keeps clocks up when the CPU is the limit."
        } else {
            "The biggest latency cut you can get, in every game that has it."
        };
        p.in_game.push(item("NVIDIA Reflex", value, why, Source::NvidiaLatencyGuide));
    }
    if gpu.dlss {
        let value = match preset {
            MaxFps => "Performance",
            Balanced => "Balanced or Quality",
            Quality => "Quality, or DLAA if you have fps to spare",
        };
        p.in_game.push(item(
            "DLSS Super Resolution",
            value,
            "Renders at a lower resolution and upscales it. Lower modes mean more fps.",
            Source::NvidiaLatencyGuide,
        ));
    }
    if gpu.frame_gen {
        let value = match preset {
            MaxFps => "Off",
            Balanced => "Off in shooters, on in single-player",
            Quality => "On",
        };
        p.in_game.push(item(
            if gpu.multi_frame_gen {
                "DLSS Multi Frame Generation"
            } else {
                "DLSS Frame Generation"
            },
            value,
            "Adds made-up frames between real ones. Looks smoother but adds some latency. Needs Hardware-accelerated GPU scheduling on.",
            Source::NvidiaLatencyGuide,
        ));
    }
}

fn amd(p: &mut Plan, setting: AmdSetting, on: bool, value: Option<i32>, shown: impl Into<String>, why: &str, source: Source) {
    p.auto.push(item(setting.name(), shown, why, source));
    p.changes.push(Change::Amd { setting, on, value });
    mark(p);
}

fn amd_plan(p: &mut Plan, gpu: &GpuCaps, cap: Option<u32>) {
    use Preset::*;
    let preset = p.preset;

    // Chill goes first: while it is on, the driver keeps Anti-Lag and Boost off.
    amd(
        p,
        AmdSetting::Chill,
        false,
        None,
        "Off",
        "Chill lowers fps to save power and turns Anti-Lag and Boost off.",
        Source::AmdSoftwareHelp,
    );
    if gpu.anti_lag {
        amd(
            p,
            AmdSetting::AntiLag,
            true,
            None,
            "On",
            "Stops the CPU from running ahead of the GPU, which cuts input lag when the GPU is busy.",
            Source::AmdAntiLag,
        );
    }
    let boost = preset == MaxFps;
    amd(
        p,
        AmdSetting::Boost,
        boost,
        None,
        if boost { "On" } else { "Off" },
        if boost {
            "Lowers resolution only while you move fast, for more fps in supported games."
        } else {
            "Off, so the picture stays sharp while you move."
        },
        Source::AmdSoftwareHelp,
    );
    let (mode, text, why) = match preset {
        MaxFps => (
            amd_vsync::ALWAYS_OFF,
            "Always off",
            "V-Sync makes frames wait for the screen. Off is fastest, but you may see tearing.",
        ),
        Balanced => (
            amd_vsync::OFF_UNLESS_APP,
            "Off, unless the game asks",
            "Each game can still turn it on.",
        ),
        Quality => (
            amd_vsync::ON_UNLESS_APP,
            // Same words as the driver panel's choice for this mode.
            "On, unless the game says no",
            "No tearing, for a little more latency.",
        ),
    };
    amd(
        p,
        AmdSetting::VSync,
        mode >= amd_vsync::ON_UNLESS_APP,
        Some(mode),
        text,
        why,
        Source::AmdSoftwareHelp,
    );

    match (preset, cap) {
        (Balanced, Some(c)) => amd(
            p,
            AmdSetting::FrameCap,
            true,
            Some(c as i32),
            format!("{c} fps"),
            "3 under your refresh rate, so FreeSync stays on and the GPU runs cooler.",
            Source::BlurBusters,
        ),
        _ => amd(
            p,
            AmdSetting::FrameCap,
            false,
            None,
            "Off",
            "No driver cap, so the game can run as fast as it likes.",
            Source::AmdSoftwareHelp,
        ),
    }
    let sharpen = preset != MaxFps;
    amd(
        p,
        AmdSetting::Sharpening,
        sharpen,
        None,
        if sharpen { "On" } else { "Off" },
        if sharpen {
            "Makes upscaled or soft images look crisper, for almost no fps cost."
        } else {
            "Off, to save every bit of GPU time."
        },
        Source::AmdSoftwareHelp,
    );

    if gpu.anti_lag_2 {
        p.in_game.push(item(
            "AMD Anti-Lag 2",
            "On, in games that have it",
            "Built into games like Counter-Strike 2 and Dota 2. Cuts more lag than driver Anti-Lag.",
            Source::AmdAntiLag,
        ));
    }
    let fsr = match preset {
        MaxFps => "Performance",
        Balanced => "Balanced or Quality",
        Quality => "Quality, or Native AA",
    };
    p.in_game.push(item(
        "AMD FSR",
        fsr,
        "Renders at a lower resolution and upscales it. Lower modes mean more fps.",
        Source::AmdSoftwareHelp,
    ));
    if gpu.afmf {
        let value = match preset {
            MaxFps => "Off",
            _ => "Only in single-player games",
        };
        p.in_game.push(item(
            "AMD Fluid Motion Frames",
            value,
            "Adds made-up frames. Smoother to look at, but adds latency. It needs V-Sync off.",
            Source::AmdSoftwareHelp,
        ));
    }
}

/// Game settings for built-in graphics. With no card, the game's own
/// settings decide most of the fps, so this list comes first.
fn built_in_in_game(p: &mut Plan, gpu: &GpuCaps) {
    let source = if gpu.vendor == Vendor::Amd {
        Source::AmdSoftwareHelp
    } else {
        Source::IntelGraphicsHelp
    };
    let upscaler = match gpu.vendor {
        Vendor::Intel => "XeSS or FSR",
        _ => "FSR",
    };
    let (res, preset, cap) = match p.preset {
        Preset::MaxFps => (
            format!("1280x720, or your screen's resolution with {upscaler} on Performance"),
            "Low",
            "30 or 60 fps, whichever it holds without dips",
        ),
        Preset::Balanced => (
            format!("1600x900, or your screen's resolution with {upscaler} on Balanced"),
            "Low, with textures on Medium if you have 16 GB of RAM",
            "A steady 40 to 60 fps",
        ),
        Preset::Quality => (
            format!("Your screen's resolution with {upscaler} on Quality"),
            "Medium",
            "30 fps, so it never drops",
        ),
    };
    p.in_game.push(item(
        "Resolution",
        res,
        "Fewer pixels is the biggest fps gain on built-in graphics. Upscaling keeps text sharp.",
        source,
    ));
    p.in_game.push(item(
        "Graphics preset",
        preset,
        "Then turn off shadows and anti-aliasing first, they cost the most.",
        source,
    ));
    p.in_game.push(item(
        "Frame cap",
        cap,
        "A cap the PC always holds feels smoother than a higher number that keeps dropping, and keeps it cooler.",
        Source::BlurBusters,
    ));
    p.in_game.push(item(
        "Other apps",
        "Close the browser and game launchers",
        "Built-in graphics shares RAM with every open app.",
        Source::IntelGraphicsHelp,
    ));
}

fn common_in_game(p: &mut Plan, gpu: &GpuCaps) {
    if gpu.integrated && gpu.vendor != Vendor::Other {
        built_in_in_game(p, gpu);
    }
    let vsync = match (p.preset, gpu.vendor) {
        (Preset::Quality, Vendor::Nvidia) => "Off (the driver does it now)",
        (Preset::Quality, _) => "On",
        _ => "Off",
    };
    p.in_game.push(item(
        "In-game V-Sync",
        vsync,
        "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.",
        Source::BlurBusters,
    ));
    p.in_game.push(item(
        "Display mode",
        "Fullscreen (borderless is fine in DX12 games)",
        "Exclusive fullscreen has the lowest latency in older DX11 games.",
        Source::BlurBusters,
    ));
    if p.preset != Preset::Quality {
        p.in_game.push(item(
            "Mouse polling rate",
            "1000 Hz (in your mouse app)",
            "125 Hz adds up to about 3 ms of delay on average.",
            Source::NvidiaLatencyGuide,
        ));
    }
}

// ---------------------------------------------------------------------------
// What the scan shows
// ---------------------------------------------------------------------------

/// One preset card in the UI.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PresetCard {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub auto: Vec<PlanItem>,
    pub in_game: Vec<PlanItem>,
}

/// The "GPU presets" part of a scan.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PresetsInfo {
    pub gpu: String,
    pub vendor: Vendor,
    pub features: Vec<String>,
    /// Refresh rate of the main screen right now, 0 if unknown.
    pub refresh_hz: u32,
    pub max_refresh_hz: u32,
    /// True when TweakHawk can change this GPU's driver settings itself.
    pub can_apply: bool,
    /// Built-in graphics, no separate card (Intel UHD or Iris, AMD Radeon Graphics).
    pub built_in: bool,
    /// Why not, when it can't. Empty otherwise.
    pub cannot_apply: String,
    pub recommended: String,
    pub reason: String,
    /// The preset TweakHawk applied last, if Undo hasn't run since.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub applied: Option<String>,
    /// TweakHawk changed driver settings and Undo can put them back, even
    /// when no preset is fully on (one that only partly took, or the panel).
    pub has_backup: bool,
    pub presets: Vec<PresetCard>,
}

/// The preset the scan suggests, and one sentence why.
pub fn recommend(gpu: &GpuCaps, low_end: bool, display: Option<&DisplayReading>) -> (Preset, String) {
    let hz = display.map(|d| d.max_hz.max(d.current_hz)).unwrap_or(0);
    if gpu.integrated && gpu.vendor != Vendor::Other {
        return (
            Preset::MaxFps,
            "Built-in graphics shares power and memory with the CPU, so every frame counts more than extra sharpness.".into(),
        );
    }
    if low_end {
        return (
            Preset::MaxFps,
            "Your PC is on the slower side, so every frame counts more than extra sharpness.".into(),
        );
    }
    if hz >= 120 {
        (
            Preset::Balanced,
            format!("Low latency, with a cap just under your {hz} Hz screen so it stays smooth and cooler."),
        )
    } else {
        (
            Preset::Balanced,
            "Low latency without pushing your GPU harder than your screen can show.".into(),
        )
    }
}

/// Builds the presets part of the scan.
pub fn presets_info(r: &Readings, gpu_name: &str, low_end: bool) -> PresetsInfo {
    let caps = detect(gpu_name);
    let displays = r.displays.as_ref().map(|d| d.as_slice()).unwrap_or(&[]);
    let display = main_display(displays);
    let (rec, reason) = recommend(&caps, low_end, display);

    let cannot_apply = match caps.vendor {
        Vendor::Nvidia | Vendor::Amd if r.gpu_api_found => String::new(),
        Vendor::Nvidia => "TweakHawk couldn't reach the NVIDIA driver. Update or reinstall it, then check again.".into(),
        Vendor::Amd => "TweakHawk couldn't reach AMD Software. Update or reinstall the AMD driver, then check again.".into(),
        Vendor::Intel if caps.integrated => "Intel's built-in graphics has no driver settings that add fps, so TweakHawk doesn't change any. Most of the fps comes from the game settings below and the fixes on the Fixes screen.".into(),
        Vendor::Intel => "TweakHawk can't change Intel Arc settings yet. The game settings below still help.".into(),
        Vendor::Other => "TweakHawk didn't find a graphics card it can set up. The game settings below still help.".into(),
    };
    let built_in = caps.integrated && caps.vendor != Vendor::Other;

    PresetsInfo {
        gpu: if gpu_name.is_empty() { "Unknown".into() } else { gpu_name.into() },
        vendor: caps.vendor,
        features: caps.feature_names(),
        refresh_hz: display.map(|d| d.current_hz).unwrap_or(0),
        max_refresh_hz: display.map(|d| d.max_hz).unwrap_or(0),
        can_apply: cannot_apply.is_empty(),
        built_in,
        cannot_apply,
        recommended: rec.id().into(),
        reason,
        applied: r.preset_applied.clone(),
        has_backup: r.gpu_backup_held || r.preset_applied.is_some(),
        presets: Preset::ALL
            .iter()
            .map(|&p| {
                let plan = plan(p, &caps, display);
                PresetCard {
                    id: p.id().into(),
                    name: p.name().into(),
                    summary: p.summary().into(),
                    auto: plan.auto,
                    in_game: plan.in_game,
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(current: u32, max: u32) -> DisplayReading {
        DisplayReading {
            device: "\\\\.\\DISPLAY1".into(),
            name: "Test screen".into(),
            current_hz: current,
            max_hz: max,
            primary: true,
            adapter: String::new(),
            ..Default::default()
        }
    }

    #[test]
    fn nvidia_generations() {
        let g = |n: &str| detect(n).generation;
        assert_eq!(g("NVIDIA GeForce GTX 970"), 9);
        assert_eq!(g("NVIDIA GeForce GTX 1060 6GB"), 10);
        assert_eq!(g("NVIDIA GeForce GTX 1660 SUPER"), 16);
        assert_eq!(g("NVIDIA GeForce RTX 2060"), 20);
        assert_eq!(g("NVIDIA GeForce RTX 4060 Laptop GPU"), 40);
        assert_eq!(g("NVIDIA GeForce RTX 5070 Ti"), 50);
        assert_eq!(g("NVIDIA RTX A4000"), 0);
        assert_eq!(g("NVIDIA Quadro RTX 4000"), 0);
        assert_eq!(g("NVIDIA RTX 5000 Ada Generation"), 0);
        assert!(!detect("NVIDIA Quadro RTX 4000").frame_gen);
        let c = detect("NVIDIA GeForce RTX 2060");
        assert!(c.reflex && c.dlss && !c.frame_gen);
        let c = detect("NVIDIA GeForce RTX 5070 Ti");
        assert!(c.frame_gen && c.multi_frame_gen);
        assert_eq!(c.feature_names(), vec!["Reflex", "DLSS", "Multi Frame Generation"]);
        assert!(!detect("NVIDIA GeForce GTX 750 Ti").reflex);
    }

    #[test]
    fn amd_generations() {
        let c = detect("AMD Radeon RX 580 2048SP");
        assert_eq!(c.generation, 500);
        assert!(c.anti_lag && !c.anti_lag_2);
        let c = detect("AMD Radeon RX 6700 XT");
        assert_eq!(c.generation, 6000);
        assert!(c.anti_lag_2 && c.afmf && !c.hypr_rx);
        let c = detect("AMD Radeon RX 9070 XT");
        assert_eq!(c.generation, 9000);
        assert!(c.hypr_rx);
        let c = detect("AMD Radeon(TM) Graphics");
        assert!(c.integrated && c.anti_lag);
        let c = detect("AMD Radeon(TM) RX Vega 11 Graphics");
        assert!(c.integrated && c.generation == 0);
        let c = detect("Radeon RX Vega 56");
        assert!(!c.integrated && c.generation == 500);
        assert!(!detect("AMD Radeon R9 390 Series").integrated);
        assert!(!detect("AMD Radeon HD 7970").integrated);
        assert!(detect("AMD Radeon R7 Graphics").integrated);
        assert!(!detect("AMD Radeon PRO W7800").integrated);
        assert!(detect("AMD Radeon 780M Graphics").integrated);
        assert_eq!(detect("Intel(R) UHD Graphics 770").vendor, Vendor::Intel);
        assert!(!detect("Intel(R) Arc(TM) A770 Graphics").integrated);
    }

    #[test]
    fn top_rate_keeps_resolution() {
        let m = |width, height, hz, interlaced| DisplayMode {
            width,
            height,
            bits: 32,
            hz,
            interlaced,
        };
        let now = m(1920, 1080, 60, false);
        let modes = [
            m(1920, 1080, 60, false),
            m(1920, 1080, 144, false),
            m(1280, 720, 240, false),
            m(1920, 1080, 165, true),
        ];
        assert_eq!(top_refresh_rate(&modes, &now), 144);
        assert_eq!(top_refresh_rate(&[], &now), 60);
    }

    #[test]
    fn every_auto_line_says_where_it_goes() {
        for name in ["NVIDIA GeForce RTX 4070", "AMD Radeon RX 7800 XT"] {
            for preset in [Preset::MaxFps, Preset::Balanced, Preset::Quality] {
                let p = plan(preset, &detect(name), None);
                assert_eq!(p.auto.len(), p.changes.len());
                for (it, ch) in p.auto.iter().zip(&p.changes) {
                    assert!(it.place.is_some(), "{}", it.label);
                    assert_eq!(it.key.as_deref(), panel_key(ch));
                }
                assert!(p.in_game.iter().all(|i| i.place.is_none()));
            }
        }
    }

    #[test]
    fn frame_cap_is_three_under() {
        assert_eq!(frame_cap_for(144), Some(141));
        assert_eq!(frame_cap_for(60), Some(57));
        assert_eq!(frame_cap_for(0), None);
    }

    fn nv_value(p: &Plan, id: u32) -> Option<u32> {
        p.changes.iter().find_map(|c| match c {
            Change::Nvidia { id: i, value } if *i == id => Some(*value),
            _ => None,
        })
    }

    #[test]
    fn nvidia_presets() {
        let gpu = detect("NVIDIA GeForce RTX 4070");
        let d = screen(144, 144);
        let max = plan(Preset::MaxFps, &gpu, Some(&d));
        assert_eq!(nv_value(&max, nv::POWER_MODE), Some(nv::POWER_PREFER_MAX));
        assert_eq!(nv_value(&max, nv::VSYNC), Some(nv::VSYNC_OFF));
        assert_eq!(nv_value(&max, nv::FRAME_CAP), Some(0));
        assert_eq!(nv_value(&max, nv::LOW_LATENCY), Some(1));

        let bal = plan(Preset::Balanced, &gpu, Some(&d));
        assert_eq!(nv_value(&bal, nv::FRAME_CAP), Some(141));
        assert_eq!(nv_value(&bal, nv::POWER_MODE), None, "Balanced leaves power alone");

        let q = plan(Preset::Quality, &gpu, Some(&d));
        assert_eq!(nv_value(&q, nv::VSYNC), Some(nv::VSYNC_ON));
        assert_eq!(nv_value(&q, nv::TEXTURE_QUALITY), Some(nv::TEXTURE_HIGH_QUALITY));
        assert_eq!(nv_value(&q, nv::FRAME_CAP), None);

        // Every shown line has a matching change, and the other way round.
        for p in [&max, &bal, &q] {
            assert_eq!(p.auto.len(), p.changes.len());
            assert!(p.in_game.iter().any(|i| i.label == "NVIDIA Reflex"));
            assert!(p.in_game.iter().any(|i| i.label == "DLSS Frame Generation"));
        }
    }

    #[test]
    fn refresh_rate_fix_only_when_low() {
        let gpu = detect("NVIDIA GeForce RTX 3060");
        let low = plan(Preset::Balanced, &gpu, Some(&screen(60, 165)));
        assert!(low.changes.contains(&Change::Refresh {
            device: "\\\\.\\DISPLAY1".into(),
            hz: 165
        }));
        assert_eq!(nv_value(&low, nv::FRAME_CAP), Some(162), "cap follows the top refresh rate");
        let fine = plan(Preset::Balanced, &gpu, Some(&screen(165, 165)));
        assert!(!fine.changes.iter().any(|c| matches!(c, Change::Refresh { .. })));
        let ntsc = plan(Preset::Balanced, &gpu, Some(&screen(59, 60)));
        assert!(
            !ntsc.changes.iter().any(|c| matches!(c, Change::Refresh { .. })),
            "59 vs 60 Hz is not a problem"
        );
        let unknown = plan(Preset::Balanced, &gpu, None);
        assert_eq!(nv_value(&unknown, nv::FRAME_CAP), None, "no cap without a known refresh rate");
    }

    #[test]
    fn amd_presets() {
        let gpu = detect("AMD Radeon RX 7800 XT");
        let d = screen(165, 165);
        let max = plan(Preset::MaxFps, &gpu, Some(&d));
        let has = |p: &Plan, s: AmdSetting, on: bool| {
            p.changes
                .iter()
                .any(|c| matches!(c, Change::Amd { setting, on: o, .. } if *setting == s && *o == on))
        };
        assert!(has(&max, AmdSetting::AntiLag, true));
        assert!(has(&max, AmdSetting::Boost, true));
        assert!(has(&max, AmdSetting::Chill, false));
        let bal = plan(Preset::Balanced, &gpu, Some(&d));
        assert!(bal.changes.contains(&Change::Amd {
            setting: AmdSetting::FrameCap,
            on: true,
            value: Some(162)
        }));
        assert!(has(&bal, AmdSetting::Boost, false));
        assert!(bal.in_game.iter().any(|i| i.label == "AMD Anti-Lag 2"));
        for p in [&max, &bal] {
            assert_eq!(p.auto.len(), p.changes.len());
            let at = |s: AmdSetting| {
                p.changes
                    .iter()
                    .position(|c| matches!(c, Change::Amd { setting, .. } if *setting == s))
            };
            assert!(
                at(AmdSetting::Chill) < at(AmdSetting::AntiLag),
                "Chill must go off before Anti-Lag goes on"
            );
        }
    }

    #[test]
    fn intel_gets_tips_only() {
        let gpu = detect("Intel(R) UHD Graphics 630");
        let p = plan(Preset::MaxFps, &gpu, Some(&screen(60, 60)));
        assert!(p.changes.is_empty());
        assert!(!p.in_game.is_empty());
    }

    #[test]
    fn recommendations() {
        let strong = detect("NVIDIA GeForce RTX 4080");
        assert_eq!(recommend(&strong, false, Some(&screen(144, 144))).0, Preset::Balanced);
        assert_eq!(recommend(&strong, true, None).0, Preset::MaxFps);
        assert_eq!(recommend(&detect("AMD Radeon(TM) Graphics"), false, None).0, Preset::MaxFps);
        assert_eq!(Preset::from_id("quality"), Some(Preset::Quality));
        assert_eq!(Preset::from_id("nope"), None);
    }

    #[test]
    fn built_in_graphics() {
        let apu = detect("AMD Radeon 780M Graphics");
        assert!(apu.integrated && apu.afmf && apu.hypr_rx, "700M gets AFMF and HYPR-RX");
        let big = detect("AMD Radeon(TM) 8060S Graphics");
        assert!(big.integrated && big.afmf);
        let old = detect("AMD Radeon 680M");
        assert!(old.integrated && !old.afmf, "RDNA 2 680M has no AFMF");
        assert!(!detect("AMD Radeon(TM) Graphics").afmf);

        let intel = detect("Intel(R) Iris(R) Xe Graphics");
        let p = plan(Preset::MaxFps, &intel, None);
        assert!(p.changes.is_empty());
        assert_eq!(p.in_game[0].label, "Resolution");
        assert!(p.in_game[0].value.contains("XeSS"));
        assert_eq!(recommend(&intel, false, None).0, Preset::MaxFps);

        let mut r = Readings::blank();
        r.displays = Ok(vec![screen(60, 60)]);
        let info = presets_info(&r, "Intel(R) UHD Graphics 620", true);
        assert!(info.built_in && !info.can_apply);
        assert!(info.cannot_apply.contains("built-in"));
        let card = presets_info(&r, "NVIDIA GeForce RTX 3060", false);
        assert!(!card.built_in);
        assert!(card.presets[0].in_game.iter().all(|i| i.label != "Resolution"));
        assert!(!detect("Intel(R) Arc(TM) A770 Graphics").integrated);
    }

    #[test]
    fn info_says_why_it_cannot_apply() {
        let mut r = Readings::blank();
        r.displays = Ok(vec![screen(60, 144)]);
        let info = presets_info(&r, "NVIDIA GeForce RTX 2060", false);
        assert!(!info.can_apply);
        assert!(info.cannot_apply.contains("NVIDIA driver"));
        r.gpu_api_found = true;
        let info = presets_info(&r, "NVIDIA GeForce RTX 2060", false);
        assert!(info.can_apply);
        assert_eq!(info.presets.len(), 3);
        assert_eq!(info.max_refresh_hz, 144);
        let intel = presets_info(&r, "Intel(R) UHD Graphics", true);
        assert!(!intel.can_apply);
    }
}
