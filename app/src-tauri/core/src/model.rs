//! The shapes of data that go back and forth.
//!
//! Two kinds live here:
//! - "Readings": raw facts the Windows side measured (a registry number, a
//!   driver date). Nothing is judged yet.
//! - "Results": what the UI shows (checks, score, fixes). `rules.rs` turns
//!   readings into results.
//!
//! `#[cfg_attr(feature = "serde", ...)]` means: "only when the serde feature
//! is on, also add JSON support". The app turns it on; the tests don't need it.
//! `rename_all = "camelCase"` makes `needs_admin` show up as `needsAdmin` in
//! JSON, which is what the TypeScript side (src/types.ts) expects.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Results (sent to the UI)
// ---------------------------------------------------------------------------

/// The script's four results (Good, Warn, Bad, Info), plus Unknown: the
/// setting couldn't be verified. Unknown never costs points and never comes
/// with a fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Status {
    Good,
    Warn,
    Bad,
    Info,
    Unknown,
}

/// What a check found a setting to be. A missing value, a permission error
/// or a call Windows doesn't support is never turned into Off: it is
/// Unknown, or Windows' own default for that version (see `state.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(tag = "kind", rename_all = "camelCase"))]
pub enum SettingState {
    On,
    Off,
    Unknown { reason: String },
}

/// One line of the report.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Check {
    pub area: String,
    pub status: Status,
    pub detail: String,
    /// Points taken off the score of 100.
    pub penalty: u32,
    /// `None` becomes "no tip" in the UI.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub tip: Option<String>,
    /// On, Off or Unknown, for a check about one Windows setting.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub state: Option<SettingState>,
    /// How we checked, in a few words ("Read live from Windows' mouse
    /// settings", "Windows 11 24H2 default (not set)").
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub source: Option<String>,
}

impl Check {
    /// Short way to build a check. `tip` can be "" for none.
    pub fn new(area: &str, status: Status, detail: impl Into<String>, penalty: u32, tip: impl Into<String>) -> Check {
        let tip: String = tip.into();
        Check {
            area: area.to_string(),
            status,
            detail: detail.into(),
            penalty,
            tip: if tip.is_empty() { None } else { Some(tip) },
            state: None,
            source: None,
        }
    }

    /// Adds what a setting was found to be and how we checked.
    pub fn with(mut self, v: &crate::state::Verdict) -> Check {
        self.state = Some(v.state.clone());
        self.source = Some(v.source.clone());
        self
    }

    /// Adds only how we checked.
    pub fn from_source(mut self, source: impl Into<String>) -> Check {
        self.source = Some(source.into());
        self
    }

    /// A setting that couldn't be verified: a neutral row, no points off,
    /// no tip and no fix.
    pub fn unknown(area: &str, v: &crate::state::Verdict) -> Check {
        let reason = match &v.state {
            SettingState::Unknown { reason } => reason.clone(),
            _ => String::new(),
        };
        Check::new(area, Status::Unknown, reason, 0, "").with(v)
    }
}

/// How risky a fix is. Risky ones are only explained, never applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Risk {
    Safe,
    Moderate,
    Risky,
}

/// How carefully to read a fix first, shown as a tag on its row.
/// - Safe: you can undo it, and it suits most PCs.
/// - Optional: read it first. It has a catch, or it can't be undone.
/// - Advanced: helps some PCs and hurts others, or only you can make it.
///   Collapsed by default with a warning, and never picked for you.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Tier {
    #[default]
    Safe,
    Optional,
    Advanced,
}

/// One startup app the person can choose to turn off.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct StartupChoice {
    /// Where it starts from plus its name (see `rules::startup_id`), because
    /// two places can each hold an app with the same name.
    pub id: String,
    pub name: String,
    /// The program it runs. Shown small, so people can tell apps apart.
    pub command: String,
    /// Installed "for all users". Turning it off needs admin.
    pub needs_admin: bool,
    /// On our list of apps you can easily open yourself (Steam, Discord...).
    pub usually_safe: bool,
    /// Keeps running in the background after sign-in (cloud sync, launchers,
    /// chat, RGB suites). See `noise::is_noisy_startup`.
    pub noisy: bool,
    /// Picked for you only when it's usually safe.
    pub selected: bool,
}

/// One launcher's web cache, measured by the scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherCache {
    /// "Steam", "Discord" or "Epic Games".
    pub name: String,
    /// Bytes of files older than a day in its cache folders.
    pub bytes: u64,
    /// The launcher is open now, so its caches are skipped.
    pub running: bool,
}

/// The Recycle Bin on every drive, as Windows' SHQueryRecycleBin says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct RecycleBin {
    pub bytes: u64,
    pub items: u64,
}

/// One of another company's scheduled tasks the person can choose to turn
/// off (see tasks.rs). Never picked for them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct TaskChoice {
    /// Its full name in Task Scheduler: folder, then name.
    pub id: String,
    pub name: String,
    /// Its Task Scheduler folder, like "\" or "\GoogleSystem\".
    pub folder: String,
    /// The program it starts. Shown small, so people can tell tasks apart.
    pub program: String,
    /// What starts it, in words ("When you sign in, Every day").
    pub when: String,
    /// The updater's name, when it's one TweakHawk knows.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub updater: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Fix {
    pub id: String,
    pub title: String,
    pub why: String,
    pub risk: Risk,
    pub undoable: bool,
    pub needs_admin: bool,
    /// True when the app only explains it and you do it yourself (BIOS, drivers).
    pub info_only: bool,
    /// Rough score points this fix should add.
    pub gain: u32,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub how_to: Option<String>,
    pub selected: bool,
    /// Only the startup fix has these: one switch per app.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub apps: Option<Vec<StartupChoice>>,
    /// Only the scheduled tasks fix has these: one switch per task.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub tasks: Option<Vec<TaskChoice>>,
    /// Only the Clean up fixes have this: how much space it frees, from the
    /// read-only scan, for the size on its row.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub bytes: Option<u64>,
    /// "What will this change?": each setting, as it is now and as it will be.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub changes: Vec<FixChange>,
    /// What it takes to see the change, like "Restart your PC". None = right away.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub restart: Option<String>,
    /// Shown under "Try it and test": never picked for you, and best judged
    /// with the fps test before and after.
    #[cfg_attr(feature = "serde", serde(default))]
    pub trial: bool,
    /// Safe, Optional or Advanced (see `Tier` and `tier_for`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub tier: Tier,
}

/// A fix's tier from its risk: a trial or a risky one is Advanced, a
/// moderate one or one that can't be undone is Optional, the rest Safe.
pub fn tier_for(f: &Fix) -> Tier {
    if f.trial || f.risk == Risk::Risky {
        Tier::Advanced
    } else if f.risk == Risk::Moderate || !f.undoable {
        Tier::Optional
    } else {
        Tier::Safe
    }
}

/// One line of "What will this change?".
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct FixChange {
    /// In words, like "Game Mode".
    pub setting: String,
    /// Where it lives, like `HKCU:\Software\Microsoft\GameBar\AutoGameModeEnabled`.
    pub place: String,
    pub now: String,
    pub new: String,
}

/// The "This PC" box in Settings.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PcInfo {
    pub name: String,
    /// "Desktop PC", "Laptop" or "Gaming laptop".
    pub kind: String,
    pub os: String,
    pub cpu: String,
    pub gpu: String,
    pub ram: String,
    pub storage: String,
    /// Windows' build and update number, like "26100.7623", so Results can
    /// say Windows changed since the last fps test. None when unread.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub windows: Option<String>,
}

/// Everything one scan gives the UI.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ScanReport {
    pub checks: Vec<Check>,
    pub score: u32,
    pub fixes: Vec<Fix>,
    pub pc: PcInfo,
    pub looks_low_end: bool,
    pub is_admin: bool,
    /// Most fps / Balanced / Best looks for this GPU (see gpu.rs).
    pub presets: crate::gpu::PresetsInfo,
    /// Desktop, laptop or gaming laptop.
    pub device: crate::device::DeviceKind,
    /// No NVIDIA, AMD Radeon RX or Intel Arc card: games run on built-in graphics.
    pub built_in_graphics: bool,
    /// Built-in graphics and a graphics card, so game profiles can offer
    /// "use the graphics card".
    pub two_gpus: bool,
    /// What runs in the background right now (see noise.rs). Read only.
    pub noise: BackgroundNoise,
    /// "My Known-Good Setup", when one is saved (see drift.rs). The scan
    /// itself leaves these empty; the Windows side fills them by reading.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub known_good: Option<crate::drift::KnownGoodInfo>,
    /// What changed since the known-good copy. Only read, never changed.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub drift: Option<crate::drift::Drift>,
}

/// The "Background noise" card: what runs besides Windows itself, before
/// anything changes. Only reads.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BackgroundNoise {
    /// Programs running besides Windows' own and TweakHawk, each counted
    /// once however many processes it has. None when the list couldn't be read.
    pub count: Option<u32>,
    /// The biggest ones, by RAM, then CPU. At most `noise::TOP`.
    pub top: Vec<NoisyApp>,
    /// Known sources of background noise found on this PC.
    pub sources: Vec<NoiseSource>,
    /// Game overlays found on, off or unclear, each with where to turn it
    /// off yourself (see `overlays.rs`). TweakHawk never changes them.
    #[cfg_attr(feature = "serde", serde(default))]
    pub overlays: Vec<OverlayFinding>,
    /// The Bloatware Radar: preinstalled Store apps found on this PC, with
    /// what each does and the RAM it uses now (see `bloat.rs`). Only read.
    /// TweakHawk never removes an app: the card opens Installed apps.
    #[cfg_attr(feature = "serde", serde(default))]
    pub bloat: Vec<BloatFinding>,
}

/// One preinstalled app the Bloatware Radar found. Only read.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BloatFinding {
    /// Its package name, like "Microsoft.BingNews".
    pub id: String,
    /// Its name as Windows shows it, like "Microsoft News".
    pub name: String,
    /// What it does, in plain words.
    pub what: String,
    /// It runs right now.
    pub running: bool,
    /// The RAM it uses now (working set, every process it runs), in MB.
    /// None when it isn't running or Windows didn't say.
    pub ram_mb: Option<u32>,
    /// The PC's policy already keeps it from running in the background.
    pub background_blocked: bool,
}

/// One game overlay, as `overlays::find` judged it. Only read.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct OverlayFinding {
    /// "steam", "discord", "nvidia", "amd", "overwolf", "rtss", "medal" or "gamebar".
    pub id: String,
    /// Its name, like "Steam overlay".
    pub name: String,
    pub state: SettingState,
    /// How we checked, in a few words.
    pub source: String,
    /// Where to turn it off yourself, like "Steam > Settings > In game".
    pub toggle: String,
}

/// What the Windows side read for the overlay check. Steam's own
/// per-account settings files only: never a game's or launcher's program
/// files, and nothing is ever written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayFiles {
    /// Steam's folder was found in the registry.
    pub steam_installed: bool,
    /// One entry per `userdata\<account>\config\localconfig.vdf`: its
    /// text, or why it wasn't read (too big, a link, not text).
    pub steam_configs: Vec<Result<String, String>>,
    /// Medal's own settings files under your app data folders: each one's
    /// text, or why it wasn't read. Empty when none was found.
    pub medal_configs: Vec<Result<String, String>>,
    /// `AppCaptureEnabled` under your account's GameDVR key. None = not saved.
    pub gamebar_capture: Option<u32>,
    /// `AllowGameDVR` from the machine-wide GameDVR policy key. None = no policy.
    pub gamebar_policy: Option<u32>,
    /// Why Windows wouldn't let either Game Bar value be read, if it didn't.
    pub gamebar_error: Option<String>,
}

/// One program on the Background noise card.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct NoisyApp {
    pub name: String,
    pub ram_mb: u32,
    /// Percent of the whole CPU, one decimal.
    pub cpu: f64,
}

/// One kind of background noise: "widgets", "cloud", "storeApps", "tips",
/// "overlays" or "rgb". The screen words each id itself.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct NoiseSource {
    pub id: String,
    /// The programs behind it that are running now, like "OneDrive".
    pub apps: Vec<String>,
    /// The fix that turns it down, when there is one. None = shown for
    /// information only: TweakHawk never closes these.
    pub fix: Option<String>,
}

/// What "use the graphics card" did for one game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct GpuChoice {
    /// Where the game is installed, like "C:\Games\cs2.exe".
    pub path: String,
    /// False when Windows was already set to use the graphics card for it.
    pub changed: bool,
}

/// One game's compatibility flags that TweakHawk added (Compatibility tab:
/// "Disable fullscreen optimizations", high DPI override "Application").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct CompatChoice {
    /// Where the game is installed, like "C:\Games\old-game.exe".
    pub path: String,
    /// The flags TweakHawk added that are on it now, like
    /// "DISABLEDXMAXIMIZEDWINDOWEDMODE". Empty when they've since come off.
    pub flags: Vec<String>,
}

// ---------------------------------------------------------------------------
// Readings (measured on Windows, judged by rules.rs)
// ---------------------------------------------------------------------------

/// One power plan from `powercfg /list`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PowerPlan {
    /// Always lower case, like 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c.
    pub guid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PowerReading {
    pub plans: Vec<PowerPlan>,
    pub active_guid: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuReading {
    pub name: String,
    pub driver_version: String,
    /// (year, month, day), or None if Windows doesn't say.
    pub driver_date: Option<(i32, u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RamStick {
    pub capacity_bytes: u64,
    /// Rated speed in MT/s.
    pub speed: Option<u32>,
    /// Speed it actually runs at.
    pub configured: Option<u32>,
    /// 26 = DDR4, 34 = DDR5.
    pub smbios_type: u32,
    /// The slot's name on the board, like "DIMM1" (DeviceLocator). Can be empty.
    pub slot: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RamReading {
    pub sticks: Vec<RamStick>,
    /// Used when the PC doesn't list sticks (some laptops and virtual machines).
    pub total_bytes_fallback: u64,
}

/// Where a startup app is registered. The same names Task Manager uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    /// True for "all users" (HKLM). Needs admin to change.
    pub machine: bool,
    /// The StartupApproved registry key that holds its on/off switch,
    /// like `HKCU:\Software\...\StartupApproved\Run`.
    pub approved_key: String,
    /// The raw on/off bytes, if any. None means "never touched" = on.
    pub approved_bytes: Option<Vec<u8>>,
}

/// One registry number as the scan read it. None = not set, unless
/// `error` says why Windows wouldn't give it (then: Couldn't verify).
#[derive(Debug, Clone, PartialEq)]
pub struct RegReading {
    pub path: String,
    pub name: String,
    pub value: Option<u32>,
    pub error: Option<String>,
}

/// One program, CPU measured over 2 seconds like the script.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessSample {
    pub name: String,
    /// Percent of the whole CPU (all cores).
    pub cpu: f64,
    pub ram_mb: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskReading {
    /// Like "C:".
    pub drive: String,
    pub free_bytes: u64,
    pub size_bytes: u64,
}

/// One screen, from Windows' display settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayReading {
    /// Windows' device name, like \\.\DISPLAY1. Needed to change it.
    pub device: String,
    /// The monitor's name, like "Generic PnP Monitor".
    pub name: String,
    pub current_hz: u32,
    /// Highest refresh rate Windows offers at the current resolution.
    pub max_hz: u32,
    pub primary: bool,
    /// The graphics chip the screen is plugged into, like "NVIDIA GeForce RTX 3060".
    pub adapter: String,
    /// That chip's own video memory in bytes, from DirectX (DXGI). Built-in
    /// chips have little or none. None when DXGI couldn't be read.
    pub adapter_vram: Option<u64>,
    /// The fastest rate the screen's own EDID lists at the resolution in
    /// use now. None when there's no EDID or it lists none at this size.
    pub edid_max_hz: Option<u32>,
    /// The refresh range in the screen's EDID, like (48, 144).
    pub vrr_range: Option<(u32, u32)>,
    /// Some(true) when the EDID lists FreeSync or HDMI VRR.
    pub vrr_capable: Option<bool>,
}

/// Windows' Virtualization-based security and Memory Integrity, from
/// Win32_DeviceGuard. Read only: TweakHawk never changes either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeviceGuardReading {
    pub vbs_running: bool,
    /// Memory Integrity (HVCI) is running.
    pub hvci_running: bool,
    /// DMA protection (IOMMU) is available, from AvailableSecurityProperties
    /// (3). None when Windows listed nothing.
    pub dma_protection: Option<bool>,
}

/// The PC's TPM, from Win32_Tpm. Read only. Windows lets only admins read
/// it, so the reading is None when it couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TpmReading {
    /// Windows lists a TPM at all.
    pub present: bool,
    /// 2 for TPM 2.0, 1 for TPM 1.2, from SpecVersion.
    pub major: Option<u32>,
    pub enabled: Option<bool>,
    pub activated: Option<bool>,
}

/// How the PC reaches the internet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkKind {
    Wired,
    WiFi,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Hdd,
    Ssd,
    Unknown,
}

/// Everything the Windows side measured. Each `Result` matches one
/// try/catch in the script: if reading failed, we show "Could not read"
/// for that part and carry on.
#[derive(Debug, Clone, PartialEq)]
pub struct Readings {
    pub computer_name: String,
    pub windows_build: u32,
    /// Case type, battery and charger (see device.rs).
    pub device: crate::device::DeviceReading,
    pub is_admin: bool,
    /// Today as days since 1970-01-01, for driver age.
    pub today_days: i64,

    pub power: Result<PowerReading, String>,
    pub game_mode: Option<u32>,
    pub app_capture: Option<u32>,
    pub historical_capture: Option<u32>,
    pub dvr_store: Option<u32>,
    pub gpu_scheduling: Option<u32>,
    /// Milliseconds since Windows last started, from GetTickCount64. With
    /// Fast Startup on, Shut down doesn't reset it. None = not read.
    pub uptime_ms: Option<u64>,
    /// Fast Startup's switch, HiberbootEnabled: 1 = on, 0 = off.
    pub hiberboot: Option<u32>,
    /// The "Require use of fast startup" policy (HiberbootEnabled under
    /// Policies): 1 = required, whatever the local switch says.
    pub hiberboot_policy: Option<u32>,
    /// Delivery Optimization's download mode: the policy (DODownloadMode),
    /// the Settings copy (DownloadMode) and the machine-wide one
    /// (DODownloadMode). 0, 99, 100 = no sharing; 1, 2, 3 = sharing.
    pub do_policy: Option<u32>,
    pub do_settings: Option<u32>,
    pub do_config: Option<u32>,
    /// The Accessibility shortcuts' switches as Windows runs them now
    /// (SystemParametersInfo dwFlags) for Sticky, Filter and Toggle Keys.
    /// None = Windows wouldn't say.
    pub access_live: [Option<u32>; 3],
    /// The same switches as saved in the registry (Flags, text), for the
    /// preview and the backup.
    pub access_saved: [Option<String>; 3],
    /// TurnOffWindowsCopilot: the PC's policy and your own (1 = off).
    pub copilot_policy_machine: Option<u32>,
    pub copilot_policy_user: Option<u32>,
    /// DisableAIDataAnalysis: the PC's policy and your own (1 = no Recall
    /// snapshots). AllowRecallEnablement: the PC's (0 = Recall removed).
    pub recall_policy_machine: Option<u32>,
    pub recall_policy_user: Option<u32>,
    pub recall_allow_machine: Option<u32>,
    /// Recall's optional feature, InstallState from Win32_OptionalFeature:
    /// 1 = enabled, 2 = disabled, 3 = absent. None = not on this PC.
    pub recall_feature: Option<u32>,
    /// Windows' update revision (UBR, the number after the build's dot) and
    /// edition (EditionID, "Core" on Home). None = not read.
    pub windows_ubr: Option<u32>,
    pub edition_id: Option<String>,
    /// Hibernation's switch, HibernateEnabled: 0 = hibernation is off.
    pub hibernate_enabled: Option<u32>,
    /// Windows' own default for it, HibernateEnabledDefault.
    pub hibernate_default: Option<u32>,
    /// Windows' power capabilities say a hibernation file is there
    /// (GetPwrCapabilities: SystemS4 and HiberFilePresent). None = not read.
    pub hiber_file: Option<bool>,
    pub gpus: Result<Vec<GpuReading>, String>,
    pub ram: Result<RamReading, String>,
    pub cores: u32,
    pub cpu_name: String,
    pub startup: Result<Vec<StartupItem>, String>,
    pub processes: Result<Vec<ProcessSample>, String>,
    /// Steam's overlay switch, read from its settings files (see `overlays.rs`).
    pub overlay_files: OverlayFiles,
    pub disk: Result<DiskReading, String>,
    pub drive_media: MediaType,
    /// TRIM for NTFS, from fsutil (needs admin). None = not read.
    pub trim_on: Option<bool>,
    /// Bytes of temp files older than a day. Ok(None) = temp folder failed
    /// the safety check, so we don't even count it.
    pub temp_bytes: Result<Option<u64>, String>,
    pub visual_fx: Option<u32>,
    pub min_animate: Option<String>,
    pub taskbar_animations: Option<u32>,
    pub transparency: Option<u32>,
    pub background_apps_disabled: Option<u32>,
    /// The values the "widgets" and "tips" fixes set, as they are now (see
    /// `noise::calm_reads`). A value missing from this list wasn't read.
    pub calm_regs: Vec<RegReading>,
    /// Settings Windows wouldn't let us read, as (setting id, reason). A
    /// value missing from the registry isn't here: that's Windows' default.
    pub unreadable: Vec<(String, String)>,
    /// "Enhance pointer precision", read live with SystemParametersInfo.
    pub mouse_accel_live: Option<bool>,
    /// AllowGameDVR from the HKLM or HKCU policy key: 0 = a policy turned
    /// Game Bar capture off. None = no policy.
    pub game_dvr_policy: Option<u32>,
    /// DirectX's saved settings text ("SwapEffectUpgradeEnable=1;..."),
    /// for "Optimizations for windowed games".
    pub directx_settings: Option<String>,
    /// "Enhance pointer precision": MouseSpeed "0" = off, "1" or "2" = on.
    pub mouse_speed: Option<String>,
    /// USB selective suspend on the active power plan, plugged in: 1 = on.
    pub usb_suspend_ac: Option<u32>,
    /// Wi-Fi Power Saving Mode on the active power plan, plugged in:
    /// 0 = Maximum Performance up to 3 = Maximum Power Saving.
    pub wifi_power_ac: Option<u32>,
    /// PCIe Link State Power Management on the active power plan, plugged in:
    /// 0 = Off, 1 = Moderate power savings, 2 = Maximum power savings.
    /// Battery (DC) is never read or changed.
    pub pcie_aspm_ac: Option<u32>,
    /// "Turn off display after" on battery for the active power plan, in
    /// seconds, 0 = never. None = no battery or Windows wouldn't say.
    pub screen_off_battery: Option<u32>,
    /// The battery driver lists a battery that isn't a UPS: the same answer
    /// as This PC's Battery health card. None = the driver couldn't be read.
    /// Win32_Battery (`device.has_battery`) also lists a UPS, so this one
    /// decides who gets "Screen off on battery".
    pub system_battery: Option<bool>,
    /// The hubs your USB mice, keyboards and receivers are on, with
    /// Device Manager's "Allow the computer to turn off this device" box
    /// for each (see `usb::hub_power`). None = the device list wasn't read.
    pub usb_hubs: Option<Vec<crate::usb::HubPower>>,
    /// Bytes in DirectX, NVIDIA and AMD shader caches older than a day.
    /// None when no cache folder passed the safety check.
    pub shader_cache_bytes: Option<u64>,
    /// Bytes of crash dumps older than a day in your own
    /// `%LOCALAPPDATA%\CrashDumps`. None when the folder is missing or
    /// didn't pass the safety check.
    pub crash_dump_bytes: Option<u64>,
    /// Bytes of files older than a week in Windows' own Temp folder
    /// (`C:\Windows\Temp`). None when it's missing, didn't pass the safety
    /// check, or Windows wouldn't let TweakHawk look inside.
    pub windows_temp_bytes: Option<u64>,
    /// The launchers' web caches (see `cleanup::LAUNCHER_CACHES`), one per
    /// launcher that has any folder that passed the safety check.
    pub launcher_caches: Vec<LauncherCache>,
    /// The size of `hiberfil.sys` at the top of the Windows drive, in bytes.
    /// None = not there or not read. Only read, never opened.
    pub hiber_bytes: Option<u64>,
    /// What's in the Recycle Bin on every drive, read only. None when
    /// Windows didn't say.
    pub recycle_bin: Option<RecycleBin>,
    /// Names from Windows' installed apps list (the Uninstall keys), for
    /// "Other optimizers". None when it couldn't be read.
    pub installed_apps: Option<Vec<String>>,
    /// Memory Management's PagingFiles lines, like `C:\pagefile.sys 0 0`.
    /// None when it couldn't be read. See stability.rs.
    pub page_files: Option<Vec<String>>,
    /// The commit limit (RAM plus every page file) in bytes.
    pub commit_limit: Option<u64>,
    /// Graphics driver resets (Display event 4101) in the last 7 days.
    pub driver_resets: Option<u32>,
    /// WHEA-Logger events in the last 7 days: (serious, corrected).
    pub whea_errors: Option<(u32, u32)>,
    /// UEFISecureBootEnabled: 1 on, 0 off. None when it couldn't be read.
    pub secure_boot: Option<u32>,
    /// Some(true) when the PC starts in UEFI mode, Some(false) for legacy BIOS.
    pub uefi: Option<bool>,

    /// Screens and their refresh rates.
    pub displays: Result<Vec<DisplayReading>, String>,
    /// Memory Integrity (HVCI): 1 = on. Read only, never changed. The
    /// registry switch, used when Win32_DeviceGuard can't be read.
    pub memory_integrity: Option<u32>,
    /// What Windows says is running, from Win32_DeviceGuard.
    pub device_guard: Option<DeviceGuardReading>,
    /// The TPM, read only. None when it couldn't be read (needs admin).
    pub tpm: Option<TpmReading>,
    /// The main graphics card's PCIe link and memory window.
    pub gpu_bus: Option<crate::hw::GpuBusReading>,
    /// The Xbox Game Bar app is installed for this user. None when Windows'
    /// app list can't be read. (Settings' Game Bar switch only stops a
    /// controller from opening it, so it isn't used here.)
    pub game_bar_app: Option<bool>,
    /// AMD's 3D V-Cache driver is installed (its service is listed).
    /// Only read on dual-CCD Ryzen X3D chips.
    pub x3d_driver: Option<bool>,
    pub network: NetworkKind,
    /// The cable connection's speed and duplex, when on a cable.
    pub ethernet: Option<crate::link::EthernetReading>,
    /// The Wi-Fi network's signal and band, when on Wi-Fi.
    pub wifi: Option<crate::link::WifiReading>,
    /// Drives that hold Steam, Epic or Xbox app games, measured. Ok(empty) =
    /// no launcher library found.
    pub game_drives: Result<Vec<crate::library::LibraryDrive>, String>,
    /// Each SSD's heat, wear and error counters. Ok(empty) = no SSD found.
    /// Err = why they couldn't be read (they need administrator).
    pub ssd_health: Result<Vec<crate::ssd_health::SsdReading>, String>,
    /// Times in the last 7 days Windows logged that firmware held the CPU
    /// below its normal speed (Kernel-Processor-Power event 37). None = the
    /// event log wasn't read.
    pub cpu_limit_events: Option<u32>,
    /// Other companies' scheduled tasks (not under \Microsoft\).
    pub scheduled_tasks: Result<Vec<crate::tasks::ScheduledTask>, String>,
    /// The NVIDIA or AMD driver library loaded, so presets can be applied.
    pub gpu_api_found: bool,
    /// Preset id from the GPU backup file, if one is applied.
    pub preset_applied: Option<String>,
    /// The GPU backup holds originals, so Undo has something to put back.
    pub gpu_backup_held: bool,
    /// The Store apps installed for you, as package full names
    /// (`Name_Version_Arch_ResourceId_PublisherId`). None = not read.
    pub app_packages: Option<Vec<String>>,
    /// Store app processes running now, by package, with their RAM. None =
    /// not read.
    pub package_processes: Option<Vec<crate::bloat::PackageProcess>>,
    /// LetAppsRunInBackground from the PC's AppPrivacy policy.
    pub app_privacy_mode: Option<u32>,
    /// LetAppsRunInBackground_ForceDenyTheseApps as Windows keeps it (a
    /// list, or text split by ";"). None = not set.
    pub app_privacy_deny: Option<crate::backup::RegData>,
    /// Edge and Chrome: installed, and their background policies.
    pub browsers: crate::bloat::BrowserReads,
    /// RestartApps in your sign-in settings: 1 = apps come back after sign-in.
    pub restart_apps: Option<u32>,
    /// Windows 11's Power mode when plugged in: the overlay id in
    /// ActiveOverlayAcPowerScheme. Empty = Balanced. None = not read.
    pub power_mode_ac: Option<String>,
}

impl Readings {
    /// A made-up "nothing read yet" PC. Tests start from this and change
    /// one thing at a time.
    pub fn blank() -> Readings {
        Readings {
            computer_name: String::new(),
            windows_build: 22631,
            device: crate::device::DeviceReading::default(),
            is_admin: false,
            today_days: 0,
            power: Err("not read".into()),
            game_mode: None,
            app_capture: None,
            historical_capture: None,
            dvr_store: None,
            gpu_scheduling: None,
            uptime_ms: None,
            hiberboot: None,
            hiberboot_policy: None,
            do_policy: None,
            do_settings: None,
            do_config: None,
            access_live: [None, None, None],
            access_saved: [None, None, None],
            copilot_policy_machine: None,
            copilot_policy_user: None,
            recall_policy_machine: None,
            recall_policy_user: None,
            recall_allow_machine: None,
            recall_feature: None,
            windows_ubr: None,
            edition_id: None,
            hibernate_enabled: None,
            hibernate_default: None,
            hiber_file: None,
            gpus: Err("not read".into()),
            ram: Err("not read".into()),
            cores: 8,
            cpu_name: "Unknown CPU".into(),
            startup: Ok(vec![]),
            processes: Ok(vec![]),
            overlay_files: OverlayFiles::default(),
            disk: Err("not read".into()),
            drive_media: MediaType::Unknown,
            trim_on: None,
            temp_bytes: Ok(None),
            visual_fx: None,
            min_animate: None,
            taskbar_animations: None,
            transparency: None,
            background_apps_disabled: None,
            calm_regs: Vec::new(),
            unreadable: Vec::new(),
            mouse_accel_live: None,
            game_dvr_policy: None,
            directx_settings: None,
            mouse_speed: None,
            usb_suspend_ac: None,
            wifi_power_ac: None,
            pcie_aspm_ac: None,
            screen_off_battery: None,
            system_battery: None,
            usb_hubs: None,
            shader_cache_bytes: None,
            crash_dump_bytes: None,
            windows_temp_bytes: None,
            launcher_caches: Vec::new(),
            hiber_bytes: None,
            recycle_bin: None,
            installed_apps: None,
            page_files: None,
            commit_limit: None,
            driver_resets: None,
            whea_errors: None,
            secure_boot: None,
            uefi: None,
            displays: Err("not read".into()),
            memory_integrity: None,
            device_guard: None,
            tpm: None,
            gpu_bus: None,
            game_bar_app: None,
            x3d_driver: None,
            network: NetworkKind::Unknown,
            ethernet: None,
            wifi: None,
            game_drives: Ok(Vec::new()),
            ssd_health: Ok(Vec::new()),
            cpu_limit_events: None,
            scheduled_tasks: Ok(Vec::new()),
            gpu_api_found: false,
            preset_applied: None,
            gpu_backup_held: false,
            app_packages: None,
            package_processes: None,
            app_privacy_mode: None,
            app_privacy_deny: None,
            browsers: crate::bloat::BrowserReads::default(),
            restart_apps: None,
            power_mode_ac: None,
        }
    }
}

// ---------------------------------------------------------------------------
// What the app tells the UI after it changes something
// ---------------------------------------------------------------------------

/// The result of "Apply fixes".
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ApplyReport {
    /// Titles of the fixes that worked.
    pub applied: Vec<String>,
    /// Titles of the fixes that had nothing to do, because Windows was
    /// already set that way. Not in `applied`: nothing changed.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub unchanged: Vec<String>,
    /// One plain sentence per fix that didn't work, or was skipped.
    pub problems: Vec<String>,
    /// Extra things worth knowing, like "Sign out to see the change".
    pub notes: Vec<String>,
    /// Only for a GPU preset: whether it's now marked as on.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub marked_on: Option<bool>,
    /// The same three results by fix id, for the chips on each fix row
    /// ("Applied Nov 30", "Didn't work"). Only Apply fills these.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub applied_ids: Vec<String>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub unchanged_ids: Vec<String>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub failed_ids: Vec<String>,
}

/// The result of "Undo all changes".
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct UndoReport {
    pub restored: u32,
    /// Settings that still need restoring. They stay in the backup file.
    pub left: Vec<String>,
    pub nothing_to_undo: bool,
    /// Plain sentences worth knowing, like what was left as it is on purpose.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub notes: Vec<String>,
}

/// The result of switching TweakHawk's Game mode on or off.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct GameModeReport {
    pub on: bool,
    /// One sentence for the Home screen, like "Using High performance".
    pub note: String,
    /// Background apps put in efficiency mode as Game mode turned on.
    pub calmed: u32,
    /// Background apps put back to normal as Game mode turned off.
    pub restored: u32,
}

/// Real numbers for the "Right now" boxes on Home.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct LiveStats {
    /// Percent of the whole CPU in use.
    pub cpu: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    /// Percent of the graphics card in use, as Task Manager counts it. None
    /// for the first second and on a PC whose Windows doesn't count it.
    pub gpu: Option<f64>,
    /// Graphics card heat in degrees Celsius, when its driver reports it to
    /// Windows (as Task Manager shows). None otherwise.
    pub gpu_temp: Option<f64>,
    /// CPU heat in degrees Celsius, only while a monitor app that reads it
    /// (HWiNFO, LibreHardwareMonitor) is open. Windows itself has no safe
    /// source, and TweakHawk installs no drivers. See cpu_heat.rs.
    pub cpu_temp: Option<f64>,
    /// The app the CPU heat came from, like "HWiNFO".
    pub cpu_temp_from: Option<String>,
}
