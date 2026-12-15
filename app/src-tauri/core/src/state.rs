//! Whether a Windows setting is On, Off or Unknown, and how we know.
//!
//! A missing registry value isn't Off. It means Windows uses its own default,
//! which can differ between Windows 10 and 11, so each rule here knows the
//! default for this build. A value Windows wouldn't let us read, or a call it
//! doesn't support, is Unknown: no points off and no fix (see rules.rs).

use crate::model::SettingState;

/// Windows 10 1903, the first build with Game Mode on by default.
pub const WIN10_1903: u32 = 18362;
/// Windows 11 22H2, the first with "Optimizations for windowed games".
pub const WIN11_22H2: u32 = 22621;
/// Windows 11 24H2, where those optimizations are on by default.
pub const WIN11_24H2: u32 = 26100;

/// A setting's state and a few words on how we checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub state: SettingState,
    pub source: String,
}

impl Verdict {
    pub fn on(source: impl Into<String>) -> Verdict {
        Verdict { state: SettingState::On, source: source.into() }
    }
    pub fn off(source: impl Into<String>) -> Verdict {
        Verdict { state: SettingState::Off, source: source.into() }
    }
    pub fn unknown(reason: impl Into<String>, source: impl Into<String>) -> Verdict {
        Verdict { state: SettingState::Unknown { reason: reason.into() }, source: source.into() }
    }
    fn of(on: bool, source: impl Into<String>) -> Verdict {
        if on { Verdict::on(source) } else { Verdict::off(source) }
    }
    pub fn is_on(&self) -> bool {
        self.state == SettingState::On
    }
    pub fn is_off(&self) -> bool {
        self.state == SettingState::Off
    }
    pub fn is_unknown(&self) -> bool {
        matches!(self.state, SettingState::Unknown { .. })
    }
}

/// Why Windows wouldn't let us read a setting, if it didn't.
pub fn failed<'a>(unreadable: &'a [(String, String)], id: &str) -> Option<&'a str> {
    unreadable.iter().find(|(k, _)| k == id).map(|(_, why)| why.as_str())
}

pub fn blocked(why: &str) -> Verdict {
    Verdict::unknown(format!("Couldn't verify: {why}"), "Windows wouldn't let TweakHawk read this")
}

const REGISTRY: &str = "Read from Windows' settings";

/// Game Mode. Missing = on from Windows 10 1903; before that the default
/// changed between builds, so we don't guess.
pub fn game_mode(raw: Option<u32>, build: u32, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match raw {
        Some(v) => Verdict::of(v != 0, REGISTRY),
        None if build >= WIN10_1903 => Verdict::on("Windows default, on (not set)"),
        None => Verdict::unknown(
            "Couldn't verify: not set, and this Windows 10 version's default isn't certain",
            "Not set",
        ),
    }
}

/// Game Bar capture. A policy that turns it off wins. Missing values mean
/// Windows' default, which is capture allowed.
pub fn capture(app: Option<u32>, store: Option<u32>, policy: Option<u32>, failed: Option<&str>) -> Verdict {
    if policy == Some(0) {
        return Verdict::off("Turned off by a Windows policy");
    }
    if let Some(why) = failed {
        return blocked(why);
    }
    if app == Some(0) || store == Some(0) {
        return Verdict::off(REGISTRY);
    }
    if app.is_none() && store.is_none() {
        Verdict::on("Windows default, on (not set)")
    } else {
        Verdict::on(REGISTRY)
    }
}

/// Background recording ("Record what happened"). Off unless set, and off
/// whenever capture itself is off.
pub fn background_recording(hist: Option<u32>, capture: &Verdict) -> Verdict {
    if !capture.is_on() {
        return Verdict { state: if capture.is_off() { SettingState::Off } else { capture.state.clone() }, source: capture.source.clone() };
    }
    match hist {
        Some(v) => Verdict::of(v == 1, REGISTRY),
        None => Verdict::off("Windows default, off (not set)"),
    }
}

/// Hardware-accelerated GPU scheduling: 2 on, 1 off. Missing means Windows
/// decides by graphics card and driver, which we can't see from here.
pub fn gpu_scheduling(raw: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match raw {
        Some(2) => Verdict::on(REGISTRY),
        Some(1) => Verdict::off(REGISTRY),
        Some(n) => Verdict::unknown(format!("Couldn't verify: Windows reports an unexpected value ({n})"), REGISTRY),
        None => Verdict::unknown(
            "Couldn't verify: not set, so Windows decides by graphics card and driver",
            "Not set",
        ),
    }
}

/// Where a Fast Startup row says it came from when a policy requires it.
pub const FAST_STARTUP_REQUIRED: &str = "Required by a policy on this PC (Require use of fast startup)";

/// True when Fast Startup is on because a policy requires it, so turning
/// off the local switch would change nothing.
pub fn fast_startup_required(v: &Verdict) -> bool {
    v.is_on() && v.source == FAST_STARTUP_REQUIRED
}

/// Fast Startup. It needs hibernation, so when hibernation is off (its own
/// switch, Windows' default for it, or no hibernation file) Fast Startup is
/// Off whatever HiberbootEnabled says. Then the "Require use of fast
/// startup" policy: 1 means it's on whatever the local switch says
/// (Microsoft: when the policy is disabled or not set, the local setting is
/// used). Otherwise the local HiberbootEnabled decides: 1 on, 0 off. Not
/// set, an odd value or a blocked read is Unknown.
pub fn fast_startup(
    hiberboot: Option<u32>,
    policy: Option<u32>,
    hibernate: Option<u32>,
    hibernate_default: Option<u32>,
    hiber_file: Option<bool>,
    failed: Option<&str>,
) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    if hibernate == Some(0) || (hibernate.is_none() && hibernate_default == Some(0)) {
        return Verdict::off("Hibernation is off in Windows' settings, so Fast Startup can't run");
    }
    if hiber_file == Some(false) {
        return Verdict::off("Windows' power settings show no hibernation file, so Fast Startup can't run");
    }
    match policy {
        Some(1) => return Verdict::on(FAST_STARTUP_REQUIRED),
        Some(0) | None => {}
        Some(n) => {
            return Verdict::unknown(format!("Couldn't verify: the Fast Startup policy has an unexpected value ({n})"), REGISTRY)
        }
    }
    match hiberboot {
        Some(1) => Verdict::on(REGISTRY),
        Some(0) => Verdict::off(REGISTRY),
        Some(n) => Verdict::unknown(format!("Couldn't verify: Windows reports an unexpected value ({n})"), REGISTRY),
        None => Verdict::unknown("Couldn't verify: Fast Startup's switch isn't set", "Not set"),
    }
}

/// Hibernation itself, for its own row and the optional desktop fix (see
/// `fast_startup` for the same switches). Its own switch first, then
/// Windows' default for it; no hibernation file means Off. Any other value
/// or a blocked read is Unknown, so no fix is offered.
pub fn hibernation(hibernate: Option<u32>, hibernate_default: Option<u32>, hiber_file: Option<bool>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    let switch = hibernate.or(hibernate_default);
    match (switch, hiber_file) {
        (Some(0), _) => Verdict::off(REGISTRY),
        (_, Some(false)) => Verdict::off(NO_HIBER_FILE),
        (Some(1), _) => Verdict::on(REGISTRY),
        (Some(n), _) => Verdict::unknown(format!("Couldn't verify: Windows reports an unexpected value ({n})"), REGISTRY),
        (None, Some(true)) => Verdict::on(HIBER_FILE_SEEN),
        (None, None) => Verdict::unknown("Couldn't verify: hibernation's switch isn't set", "Not set"),
    }
}

/// The graphics card's interrupt mode, from its MSISupported value. Read
/// only: TweakHawk never changes device settings.
pub fn gpu_msi(msi: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match msi {
        Some(1) => Verdict::on(MSI_SOURCE),
        Some(0) => Verdict::off(MSI_SOURCE),
        Some(n) => Verdict::unknown(format!("Couldn't verify: Windows reports an unexpected value ({n})"), MSI_SOURCE),
        None => Verdict::unknown("Couldn't verify: the card's MSI setting isn't saved, so its driver decides", "Not set"),
    }
}

const MSI_SOURCE: &str = "Read from the graphics card's device settings in Windows (MSISupported)";

const NO_HIBER_FILE: &str = "Windows' power settings show no hibernation file";
const HIBER_FILE_SEEN: &str = "Windows' power settings show a hibernation file";

/// Where a Delivery Optimization row says it came from when a policy sets it.
pub const DO_FROM_POLICY: &str = "Set by a policy on this PC (Delivery Optimization download mode)";

/// The download mode that counts, from the first place that has one: the
/// policy, then Settings' copy, then the machine-wide value. None = not set
/// anywhere.
pub fn delivery_mode(policy: Option<u32>, settings: Option<u32>, config: Option<u32>) -> Option<u32> {
    policy.or(settings).or(config)
}

/// True when a policy decides Delivery Optimization's sharing, so TweakHawk
/// leaves it alone.
pub fn delivery_policy_managed(v: &Verdict) -> bool {
    v.source == DO_FROM_POLICY
}

/// Delivery Optimization's sharing with other PCs (On = sharing). Microsoft's
/// download modes: 0 HTTP only, 99 simple, 100 bypass (deprecated in
/// Windows 11) share nothing; 1 local network, 2 group, 3 internet share.
/// Not set anywhere is Windows' default, local network sharing ("Default is
/// configured to LAN(1)"). Any other value or a blocked read is Unknown.
/// Sharing off never stops Windows Update: updates still come from Microsoft.
pub fn delivery_sharing(policy: Option<u32>, settings: Option<u32>, config: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    let source = if policy.is_some() { DO_FROM_POLICY } else { REGISTRY };
    match delivery_mode(policy, settings, config) {
        Some(0 | 99 | 100) => Verdict::off(source),
        Some(1..=3) => Verdict::on(source),
        Some(n) => Verdict::unknown(format!("Couldn't verify: Windows reports an unexpected download mode ({n})"), source),
        None => Verdict::on("Windows default: sharing with PCs on your local network (not set)"),
    }
}

/// Windows 11's first build.
pub const WIN11: u32 = 22000;
/// Recall's DisableAIDataAnalysis policy works from Windows 11 24H2 build
/// 26100.3915 (KB5055627) on, on Pro, Enterprise and Education.
pub const RECALL_POLICY_FROM: (u32, u32) = (26100, 3915);

/// Where the Accessibility shortcuts row says it came from.
pub const ACCESS_LIVE: &str = "Read live from Windows (SystemParametersInfo)";
pub const ACCESS_SAVED: &str = "Read from Windows' saved Accessibility settings";

/// Each shortcut's switches: Windows' live answer, or the saved text when
/// Windows wouldn't say. The bool is true when all three came live.
pub fn access_flags(live: &[Option<u32>; 3], saved: &[Option<String>; 3]) -> ([Option<u32>; 3], bool) {
    let mut out = [None; 3];
    let mut all_live = true;
    for i in 0..3 {
        out[i] = match live[i] {
            Some(v) => Some(v),
            None => {
                all_live = false;
                crate::parse::parse_flags(saved[i].as_deref())
            }
        };
    }
    (out, all_live)
}

/// The Sticky, Filter and Toggle Keys shortcuts (On = at least one can pop
/// up mid-game: its shortcut is on while the feature itself is off). A
/// feature you have running counts as in use and is never changed. If none
/// is armed and one can't be read, it's Unknown, never Off.
pub fn access_hotkeys(flags: [Option<u32>; 3], all_live: bool, failed: Option<&str>) -> Verdict {
    let source = if all_live { ACCESS_LIVE } else { ACCESS_SAVED };
    if flags.iter().flatten().any(|f| crate::parse::hotkey_armed(*f)) {
        return Verdict::on(source);
    }
    if flags.iter().any(Option::is_none) {
        return match failed {
            Some(why) => blocked(why),
            None => Verdict::unknown("Couldn't verify: Windows wouldn't say how its Accessibility shortcuts are set", source),
        };
    }
    Verdict::off(source)
}

/// Where the Copilot row says it came from when the PC's policy sets it.
pub const COPILOT_FROM_POLICY: &str = "Set by a policy on this PC (Turn off Windows Copilot)";

/// The older Copilot sidebar's policy (On = allowed, Off = turned off).
/// The PC's policy wins over your own; not set is Windows' default, allowed.
/// Only 0 and 1 are known values; anything else is Unknown.
pub fn copilot(machine: Option<u32>, user: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    let read = |v: u32, source: &'static str| match v {
        1 => Verdict::off(source),
        0 => Verdict::on(source),
        n => Verdict::unknown(format!("Couldn't verify: the Copilot policy has an unexpected value ({n})"), source),
    };
    match (machine, user) {
        (Some(v), _) => read(v, COPILOT_FROM_POLICY),
        (None, Some(v)) => read(v, REGISTRY),
        (None, None) => Verdict::on("Windows default: allowed (no policy set)"),
    }
}

/// Where the Recall row says it came from when the PC's policy sets it.
pub const RECALL_FROM_POLICY: &str = "Set by a policy on this PC (Recall)";

/// Whether Recall is allowed to save snapshots (On = allowed; it still only
/// saves them if you turned it on in Settings). None = Recall isn't
/// switched on as a Windows feature here, so there's no row. The PC's
/// policies win: AllowRecallEnablement 0 removes Recall, and its
/// DisableAIDataAnalysis wins over your own.
pub fn recall_snapshots(
    feature: Option<u32>,
    allow_machine: Option<u32>,
    machine: Option<u32>,
    user: Option<u32>,
    failed: Option<&str>,
) -> Option<Verdict> {
    if let Some(why) = failed {
        return Some(blocked(why));
    }
    if feature != Some(1) {
        return None;
    }
    let odd = |n: u32, source: &'static str| Verdict::unknown(format!("Couldn't verify: a Recall policy has an unexpected value ({n})"), source);
    match allow_machine {
        Some(0) => return Some(Verdict::off(RECALL_FROM_POLICY)),
        None | Some(1) => {}
        Some(n) => return Some(odd(n, RECALL_FROM_POLICY)),
    }
    let read = |v: u32, source: &'static str| match v {
        1 => Verdict::off(source),
        0 => Verdict::on(source),
        n => odd(n, source),
    };
    Some(match (machine, user) {
        (Some(v), _) => read(v, RECALL_FROM_POLICY),
        (None, Some(v)) => read(v, REGISTRY),
        (None, None) => Verdict::on("Windows default: allowed (no policy set)"),
    })
}

/// True when the Recall policy can work here: Windows 11 24H2 26100.3915 or
/// later, and not Home (EditionID "Core..."). An unread edition is a no.
pub fn recall_policy_supported(build: u32, ubr: Option<u32>, edition: Option<&str>) -> bool {
    let (b, rev) = RECALL_POLICY_FROM;
    let new_enough = build > b || (build == b && ubr.is_some_and(|u| u >= rev));
    let not_home = edition.is_some_and(|e| !e.trim().is_empty() && !e.trim().to_ascii_lowercase().starts_with("core"));
    new_enough && not_home
}

/// "Restart apps after signing in" (RestartApps: 1 = on). Not set is
/// Windows' default, off.
pub fn restart_apps(raw: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match raw {
        None => Verdict::off("Windows default, off (not set)"),
        Some(0) => Verdict::off(REGISTRY),
        Some(1) => Verdict::on(REGISTRY),
        Some(n) => Verdict::unknown(format!("Couldn't verify: the setting has an unexpected value ({n})"), REGISTRY),
    }
}

/// The first Windows 11 update with Xbox mode (the full screen
/// experience on PCs): build 26100 or 26200, update 8328 (April 2026).
/// Microsoft turns it on for PCs a few at a time, and not in every country.
pub const XBOX_MODE_FROM: u32 = 8328;
pub const XBOX_MODE_SOURCE: &str = "Read from your Windows version. Windows keeps no switch TweakHawk can read for Xbox mode";

/// Xbox mode, only from the Windows version: TweakHawk never reads or
/// changes Windows' hidden feature switches. Unknown where this Windows
/// can have it, Off where it's too old. None before Windows 11.
pub fn xbox_mode(build: u32, ubr: Option<u32>) -> Option<Verdict> {
    if build < WIN11 {
        return None;
    }
    let can_have = match build {
        26100 | 26200 => match ubr {
            Some(u) => u >= XBOX_MODE_FROM,
            None => return Some(Verdict::unknown("Couldn't verify: Windows' update number wasn't read", XBOX_MODE_SOURCE)),
        },
        b => b > 26200,
    };
    Some(if can_have {
        Verdict::unknown("Windows doesn't say whether it's on here", XBOX_MODE_SOURCE)
    } else {
        Verdict::off(XBOX_MODE_SOURCE)
    })
}

/// Days of uptime from which the Uptime row suggests a clean restart.
pub const LONG_UPTIME_DAYS: u64 = 7;

/// Uptime in words: "3 days, 4 hours", "5 hours, 12 minutes", "8 minutes".
pub fn uptime_text(ms: u64) -> String {
    let mins = ms / 60_000;
    let (d, h, m) = (mins / 1440, mins / 60 % 24, mins % 60);
    let unit = |n: u64, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    if d > 0 {
        format!("{}, {}", unit(d, "day"), unit(h, "hour"))
    } else if h > 0 {
        format!("{}, {}", unit(h, "hour"), unit(m, "minute"))
    } else {
        unit(m, "minute")
    }
}

/// "Optimizations for windowed games". None when this Windows doesn't have
/// the switch. Missing = on from 24H2, off on 22H2 and 23H2.
pub fn windowed(saved: Option<bool>, build: u32, failed: Option<&str>) -> Option<Verdict> {
    if build < WIN11_22H2 {
        return None;
    }
    if let Some(why) = failed {
        return Some(blocked(why));
    }
    Some(match saved {
        Some(on) => Verdict::of(on, REGISTRY),
        None if build >= WIN11_24H2 => Verdict::on("Windows 11 24H2 default, on (not set)"),
        None => Verdict::off("Windows 11 22H2 and 23H2 default, off (not set)"),
    })
}

/// Windows' "Variable refresh rate" for games. Its default isn't the same
/// on every PC, so not set stays Unknown.
pub fn variable_refresh(saved: Option<bool>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match saved {
        Some(on) => Verdict::of(on, REGISTRY),
        None => Verdict::unknown("Couldn't verify: not set, so Windows uses its own default", "Not set"),
    }
}

/// "Enhance pointer precision". The live answer from Windows wins over the
/// saved one. Missing = on, Windows' default.
pub fn mouse_accel(live: Option<bool>, saved: Option<&str>, failed: Option<&str>) -> Verdict {
    if let Some(on) = live {
        return Verdict::of(on, "Read live from Windows' mouse settings");
    }
    if let Some(why) = failed {
        return blocked(why);
    }
    match saved.map(str::trim) {
        Some(v) => Verdict::of(v != "0", REGISTRY),
        None => Verdict::on("Windows default, on (not set)"),
    }
}

/// USB selective suspend, from the plan in use. Windows always answers for
/// its own setting, so no answer is Unknown, never off.
pub fn usb_suspend(ac: Option<u32>, failed: Option<&str>) -> Verdict {
    match (ac, failed) {
        (Some(v), _) => Verdict::of(v != 0, "Read from your active power plan"),
        (None, Some(why)) => blocked(why),
        (None, None) => Verdict::unknown("Couldn't verify: the power plan didn't answer", "Read from your active power plan"),
    }
}

/// Device Manager's "Allow the computer to turn off this device to save
/// power" box on the hubs a mouse, keyboard or receiver is on. On when any
/// of them is ticked, Off only when every one says unticked, and Unknown
/// otherwise (with the first hub's reason). None when there are no hubs.
pub fn usb_hub_power(hubs: &[crate::usb::HubPower]) -> Option<Verdict> {
    let source = crate::usb::HUB_POWER_SOURCE;
    if hubs.is_empty() {
        return None;
    }
    if hubs.iter().any(|h| h.state == SettingState::On) {
        return Some(Verdict::on(source));
    }
    if hubs.iter().all(|h| h.state == SettingState::Off) {
        return Some(Verdict::off(source));
    }
    let reason = hubs
        .iter()
        .find_map(|h| match &h.state {
            SettingState::Unknown { reason } => Some(reason.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "Couldn't verify".into());
    Some(Verdict::unknown(reason, source))
}

/// Wi-Fi power saving while plugged in, from the plan in use. On means any
/// Power Saving Mode other than Maximum Performance (0). A value Windows
/// doesn't have is Unknown, never a guess.
pub fn wifi_power_saving(ac: Option<u32>, failed: Option<&str>) -> Verdict {
    const SOURCE: &str = "Read from your active power plan: Wireless Adapter Settings > Power Saving Mode, plugged in";
    match (ac, failed) {
        (Some(0), _) => Verdict::off(SOURCE),
        (Some(v), _) if v <= crate::paths::WIFI_POWER_SAVING_MAX => Verdict::on(SOURCE),
        (Some(_), _) => Verdict::unknown("Couldn't verify: the power plan gave a value Windows doesn't list", SOURCE),
        (None, Some(why)) => blocked(why),
        (None, None) => Verdict::unknown("Couldn't verify: the power plan didn't answer", SOURCE),
    }
}

/// PCIe Link State Power Management while plugged in, from the plan in use.
/// 0 = Off, 1 = Moderate power savings, 2 = Maximum power savings.
/// Battery (DC) is never read or changed.
pub fn pcie_aspm(ac: Option<u32>, failed: Option<&str>) -> Verdict {
    const SOURCE: &str = "Read from your active power plan: PCI Express > Link State Power Management, plugged in";
    match (ac, failed) {
        (Some(0), _) => Verdict::off(SOURCE),
        (Some(v), _) if v <= crate::paths::PCIE_ASPM_MAX => Verdict::on(SOURCE),
        (Some(_), _) => Verdict::unknown("Couldn't verify: the power plan gave a value Windows doesn't list", SOURCE),
        (None, Some(why)) => blocked(why),
        (None, None) => Verdict::unknown("Couldn't verify: the power plan didn't answer", SOURCE),
    }
}

/// Animations and shadows. "Let Windows choose" (not set) means on.
pub fn animations(vfx: Option<u32>, min_animate: Option<&str>, taskbar: Option<u32>, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    if vfx == Some(2) || (min_animate == Some("0") && taskbar == Some(0)) {
        return Verdict::off(REGISTRY);
    }
    if vfx.is_none() && min_animate.is_none() && taskbar.is_none() {
        Verdict::on("Windows default, on (not set)")
    } else {
        Verdict::on(REGISTRY)
    }
}

/// A plain on/off switch whose default (not set) is on: transparency, Store
/// apps in the background. `off` is the value that means off.
pub fn switch_default_on(raw: Option<u32>, off: u32, failed: Option<&str>) -> Verdict {
    if let Some(why) = failed {
        return blocked(why);
    }
    match raw {
        Some(v) => Verdict::of(v != off, REGISTRY),
        None => Verdict::on("Windows default, on (not set)"),
    }
}

/// How we checked, for checks that aren't about one switch.
pub fn source_for(area: &str) -> Option<&'static str> {
    Some(match area {
        "Power plan" | "Laptop power mode" | "Battery saver" => "Read from Windows' power settings",
        "PC type" | "Charger" => "Read from Windows' system info",
        "GPU driver" | "Other GPU" | "RAM size" | "RAM speed" | "RAM" | "RAM channels" | "CPU" => "Read from Windows' hardware list",
        "Startup apps" => "Read from your startup list",
        "Background CPU" | "Top RAM users" | "Background" | "RGB and device apps" => "Measured over 2 seconds",
        "Game overlays" => crate::overlays::SOURCE,
        "Disk space" | "Drive type" | "Temp files" | "Shader caches" => "Read from your drives",
        "SSD TRIM" => "Read with fsutil",
        "PCIe power saving" => "Read from your active power plan: PCI Express > Link State Power Management, plugged in",
        "Refresh rate" | "Variable refresh" | "Screen cable" | "Other screens" => "Read from Windows' display settings",
        "Screen max" => "Read from your screen's own list of modes and Windows' display settings",
        "PCIe lanes" | "Resizable BAR" => "Read from the graphics card's driver",
        "Memory Integrity" => "Read from Windows' security status",
        "Connection" | "Cable speed" => "Read from your network adapters",
        "Wi-Fi signal" | "Wi-Fi band" => "Read from Windows' Wi-Fi list",
        "Game drives" | "Game drive space" => "Read from Steam, Epic and Xbox app libraries and your drives",
        "SSD headroom" => "Read from your drives and your Steam, Epic and Xbox app libraries",
        "SSD health" => crate::ssd_health::SOURCE,
        "CPU slowdowns" => "Read from Windows' event log, last 7 days",
        "Scheduled updaters" => "Read from Task Scheduler",
        "Other optimizers" => "Read from your installed apps and the apps running now",
        "FACEIT and PawnIO" => "Read from your installed apps and the apps running now",
        a if a.starts_with("Anti-cheat: ") => crate::anticheat::READY_SOURCE,
        "Page file" => "Read from Windows' memory settings",
        "Graphics driver resets" | "Hardware errors" => "Read from Windows' event log",
        "Secure Boot" => "Read from Windows' boot settings",
        "RAM sticks" => "Read from Windows' hardware list",
        "Uptime" => "Read live from Windows' uptime counter",
        "Widgets" | "Tips and ads" => REGISTRY,
        "X3D driver" | "Xbox Game Bar" => "Read from your installed drivers and apps",
        "Preinstalled apps" => "Read from your Store app list and the apps running now",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_value_is_never_off_where_windows_defaults_on() {
        assert!(game_mode(None, 22631, None).is_on());
        assert!(game_mode(None, WIN10_1903, None).is_on());
        assert!(game_mode(None, 17763, None).is_unknown(), "old Windows 10: no guess");
        assert!(game_mode(Some(0), 22631, None).is_off());
        assert!(capture(None, None, None, None).is_on());
        assert!(mouse_accel(None, None, None).is_on());
        assert!(animations(None, None, None, None).is_on());
        assert!(switch_default_on(None, 0, None).is_on());
        assert!(switch_default_on(None, 1, None).is_on());
        assert!(switch_default_on(Some(1), 1, None).is_off());
        assert!(game_mode(None, 22631, None).source.contains("not set"));
    }

    #[test]
    fn restart_apps_is_off_by_default() {
        assert!(restart_apps(None, None).is_off());
        assert!(restart_apps(Some(1), None).is_on());
        assert!(restart_apps(Some(0), None).is_off());
        assert!(restart_apps(Some(5), None).is_unknown());
        assert!(restart_apps(Some(1), Some("denied")).is_unknown());
    }

    #[test]
    fn xbox_mode_only_follows_the_windows_version() {
        assert_eq!(xbox_mode(19045, Some(5000)), None, "Windows 10: no row");
        assert!(xbox_mode(22631, Some(5000)).unwrap().is_off());
        assert!(xbox_mode(26100, Some(8327)).unwrap().is_off());
        assert!(xbox_mode(26100, Some(8328)).unwrap().is_unknown(), "can have it, but Windows doesn't say");
        assert!(xbox_mode(26200, Some(9000)).unwrap().is_unknown());
        assert!(xbox_mode(26200, None).unwrap().is_unknown());
        assert!(xbox_mode(27000, None).unwrap().is_unknown());
    }

    #[test]
    fn windowed_games_follow_the_build() {
        assert_eq!(windowed(None, 22000, None), None, "no switch before 22H2");
        assert!(windowed(None, WIN11_24H2, None).unwrap().is_on(), "24H2 turns it on by default");
        assert!(windowed(None, 22631, None).unwrap().is_off(), "23H2 default is off");
        assert!(windowed(Some(false), WIN11_24H2, None).unwrap().is_off(), "a saved choice wins");
        assert!(windowed(Some(true), 22621, None).unwrap().is_on());
        assert!(windowed(None, 26100, None).unwrap().source.contains("24H2"));
    }

    #[test]
    fn a_blocked_read_is_unknown_not_off() {
        let why = Some("access denied");
        for v in [
            game_mode(None, 22631, why),
            capture(None, None, None, why),
            gpu_scheduling(None, why),
            windowed(None, 22631, why).unwrap(),
            variable_refresh(None, why),
            mouse_accel(None, None, why),
            usb_suspend(None, why),
            wifi_power_saving(None, why),
            animations(None, None, None, why),
            switch_default_on(None, 0, why),
            fast_startup(Some(1), None, Some(1), None, Some(true), why),
            fast_startup(None, None, None, None, None, why),
        ] {
            assert!(v.is_unknown(), "{v:?}");
            assert!(matches!(&v.state, SettingState::Unknown { reason } if reason.contains("access denied")));
        }
        assert!(usb_suspend(None, None).is_unknown(), "no answer is never off");
        assert_eq!(failed(&[("mouse".into(), "denied".into())], "mouse"), Some("denied"));
        assert_eq!(failed(&[("mouse".into(), "denied".into())], "gameMode"), None);
    }

    #[test]
    fn live_answers_and_policies_win() {
        assert!(mouse_accel(Some(false), Some("1"), None).is_off());
        assert!(mouse_accel(Some(true), Some("0"), Some("denied")).is_on());
        assert!(mouse_accel(Some(true), None, None).source.contains("live"));
        let by_policy = capture(Some(1), Some(1), Some(0), None);
        assert!(by_policy.is_off() && by_policy.source.contains("policy"));
        assert!(capture(Some(1), None, Some(1), None).is_on(), "a policy that allows it changes nothing");
        assert!(background_recording(Some(1), &by_policy).is_off());
        assert!(background_recording(None, &capture(None, None, None, None)).is_off());
        assert!(background_recording(Some(1), &capture(None, None, None, None)).is_on());
    }

    #[test]
    fn fast_startup_follows_hibernation_and_never_guesses() {
        assert!(fast_startup(Some(1), None, Some(1), Some(1), Some(true), None).is_on());
        assert!(fast_startup(Some(1), None, None, None, None, None).is_on(), "the switch alone is enough when hibernation wasn't read");
        assert!(fast_startup(Some(0), None, Some(1), None, Some(true), None).is_off());
        // Hibernation off means Fast Startup can't run, whatever its switch says.
        let hib_off = fast_startup(Some(1), None, Some(0), Some(1), Some(true), None);
        assert!(hib_off.is_off() && hib_off.source.contains("Hibernation is off"), "{hib_off:?}");
        assert!(fast_startup(Some(1), None, None, Some(0), None, None).is_off(), "Windows' default for hibernation is off");
        assert!(fast_startup(Some(1), None, Some(1), Some(0), None, None).is_on(), "a saved switch wins over the default");
        let no_file = fast_startup(Some(1), None, Some(1), None, Some(false), None);
        assert!(no_file.is_off() && no_file.source.contains("hibernation file"));
        // Not set, or a value we don't know, is never Off.
        assert!(fast_startup(None, None, Some(1), None, Some(true), None).is_unknown());
        assert!(fast_startup(None, None, None, None, None, None).is_unknown());
        assert!(fast_startup(Some(5), None, None, None, None, None).is_unknown());
        // A blocked read is Unknown even when hibernation reads as off.
        assert!(fast_startup(None, None, Some(0), None, None, Some("access denied")).is_unknown());
        assert_eq!(source_for("Uptime"), Some("Read live from Windows' uptime counter"));
    }

    #[test]
    fn accessibility_shortcuts_use_the_live_answer_and_never_guess() {
        let none: [Option<String>; 3] = [None, None, None];
        // Windows' usual values: all three armed.
        let (f, live) = access_flags(&[Some(510), Some(126), Some(62)], &none);
        assert!(live);
        let v = access_hotkeys(f, live, None);
        assert!(v.is_on() && v.source == ACCESS_LIVE);
        // All three shortcuts off: Off.
        assert!(access_hotkeys([Some(506), Some(122), Some(58)], true, None).is_off());
        // A feature you have running isn't armed (you use it).
        assert!(access_hotkeys([Some(511), Some(122), Some(58)], true, None).is_off());
        // One still armed is enough for On, even if another can't be read.
        assert!(access_hotkeys([Some(506), None, Some(62)], false, None).is_on());
        // None armed and one unread: Unknown, never Off.
        assert!(access_hotkeys([Some(506), None, Some(58)], false, None).is_unknown());
        assert!(access_hotkeys([Some(506), None, Some(58)], false, Some("access denied")).is_unknown());
        // The saved text fills in where Windows won't say live.
        let saved = [Some("510".to_string()), Some("junk".to_string()), None];
        let (f, live) = access_flags(&[None, None, Some(58)], &saved);
        assert_eq!((f, live), ([Some(510), None, Some(58)], false));
        assert_eq!(access_hotkeys(f, live, None).source, ACCESS_SAVED);
        // Live wins over saved.
        let (f, _) = access_flags(&[Some(506), Some(122), Some(58)], &[Some("510".into()), Some("126".into()), Some("62".into())]);
        assert!(access_hotkeys(f, true, None).is_off());
    }

    #[test]
    fn copilot_policy_reads_the_pc_first_then_yours() {
        assert!(copilot(None, None, None).is_on());
        assert!(copilot(None, Some(1), None).is_off());
        assert!(copilot(None, Some(0), None).is_on());
        assert!(copilot(None, Some(7), None).is_unknown());
        // The PC's policy wins either way, and is marked as a policy.
        let p = copilot(Some(1), Some(0), None);
        assert!(p.is_off() && p.source == COPILOT_FROM_POLICY);
        let p0 = copilot(Some(0), Some(1), None);
        assert!(p0.is_on() && p0.source == COPILOT_FROM_POLICY);
        assert!(copilot(Some(2), None, None).is_unknown());
        assert!(copilot(None, Some(1), Some("access denied")).is_unknown());
    }

    #[test]
    fn recall_row_only_where_recall_is_on_and_the_pc_policy_wins() {
        // Not switched on as a feature (or absent): no row at all.
        for feature in [None, Some(2), Some(3)] {
            assert_eq!(recall_snapshots(feature, None, None, None, None), None);
        }
        // A read Windows refused is Unknown, shown as a row.
        assert!(recall_snapshots(None, None, None, None, Some("WMI said no")).unwrap().is_unknown());
        let on = Some(1);
        assert!(recall_snapshots(on, None, None, None, None).unwrap().is_on());
        assert!(recall_snapshots(on, None, None, Some(1), None).unwrap().is_off());
        assert!(recall_snapshots(on, None, None, Some(0), None).unwrap().is_on());
        assert!(recall_snapshots(on, None, None, Some(5), None).unwrap().is_unknown());
        // The PC's policies win.
        let r = recall_snapshots(on, Some(0), None, Some(0), None).unwrap();
        assert!(r.is_off() && r.source == RECALL_FROM_POLICY);
        let m = recall_snapshots(on, None, Some(1), Some(0), None).unwrap();
        assert!(m.is_off() && m.source == RECALL_FROM_POLICY);
        let m0 = recall_snapshots(on, Some(1), Some(0), Some(1), None).unwrap();
        assert!(m0.is_on() && m0.source == RECALL_FROM_POLICY);
        assert!(recall_snapshots(on, Some(9), None, None, None).unwrap().is_unknown());
    }

    #[test]
    fn recall_policy_needs_24h2_3915_and_not_home() {
        assert!(recall_policy_supported(26100, Some(3915), Some("Professional")));
        assert!(recall_policy_supported(26100, Some(4000), Some("Enterprise")));
        assert!(recall_policy_supported(26200, None, Some("Education")));
        assert!(!recall_policy_supported(26100, Some(3914), Some("Professional")));
        assert!(!recall_policy_supported(26100, None, Some("Professional")), "unknown revision: no");
        assert!(!recall_policy_supported(22631, Some(9999), Some("Professional")));
        for home in ["Core", "CoreN", "CoreSingleLanguage", "coreCountrySpecific"] {
            assert!(!recall_policy_supported(26200, Some(1), Some(home)), "{home}");
        }
        assert!(!recall_policy_supported(26200, Some(1), None), "unknown edition: no");
        assert!(!recall_policy_supported(26200, Some(1), Some(" ")));
    }

    #[test]
    fn delivery_optimization_reads_every_mode_and_never_guesses() {
        // Every documented mode, wherever it's saved.
        for (mode, on) in [(0, false), (1, true), (2, true), (3, true), (99, false), (100, false)] {
            for v in [
                delivery_sharing(None, None, Some(mode), None),
                delivery_sharing(None, Some(mode), None, None),
                delivery_sharing(Some(mode), None, None, None),
            ] {
                assert_eq!(v.is_on(), on, "mode {mode}");
                assert_eq!(v.is_off(), !on, "mode {mode}");
            }
        }
        // Not set anywhere: Windows' default, local network sharing.
        let d = delivery_sharing(None, None, None, None);
        assert!(d.is_on() && d.source.contains("Windows default") && !delivery_policy_managed(&d));
        // Odd values and blocked reads are Unknown, never Off.
        for odd in [4, 63, 64, 101] {
            assert!(delivery_sharing(None, None, Some(odd), None).is_unknown(), "{odd}");
        }
        assert!(delivery_sharing(None, None, None, Some("access denied")).is_unknown());
        assert!(delivery_sharing(None, None, Some(0), Some("access denied")).is_unknown());
        // Order: policy, then Settings, then Config.
        assert_eq!(delivery_mode(Some(1), Some(0), Some(0)), Some(1));
        assert_eq!(delivery_mode(None, Some(3), Some(0)), Some(3));
        assert_eq!(delivery_mode(None, None, Some(0)), Some(0));
        let p = delivery_sharing(Some(1), Some(0), Some(0), None);
        assert!(p.is_on() && delivery_policy_managed(&p));
        let p0 = delivery_sharing(Some(0), Some(3), None, None);
        assert!(p0.is_off() && delivery_policy_managed(&p0), "a policy is managed whether it shares or not");
        assert!(!delivery_policy_managed(&delivery_sharing(None, Some(3), Some(0), None)));
    }

    #[test]
    fn a_policy_that_requires_fast_startup_wins_over_the_local_switch() {
        // Policy 1: on, even with the local switch at 0 or not set.
        for local in [Some(0), Some(1), None] {
            let v = fast_startup(local, Some(1), Some(1), None, Some(true), None);
            assert!(v.is_on() && fast_startup_required(&v), "{local:?}");
            assert_eq!(v.source, FAST_STARTUP_REQUIRED);
        }
        // Policy 0 or not set: the local switch decides, and it's not "required".
        let local_on = fast_startup(Some(1), Some(0), Some(1), None, Some(true), None);
        assert!(local_on.is_on() && !fast_startup_required(&local_on));
        assert!(fast_startup(Some(0), Some(0), Some(1), None, Some(true), None).is_off());
        // An odd policy value is never guessed either way.
        assert!(fast_startup(Some(0), Some(7), Some(1), None, Some(true), None).is_unknown());
        // Hibernation off still means Fast Startup can't run, policy or not.
        assert!(fast_startup(Some(1), Some(1), Some(0), None, None, None).is_off());
        // A blocked read (the policy's included) is Unknown, never Off.
        assert!(fast_startup(Some(0), None, Some(1), None, None, Some("access denied")).is_unknown());
    }

    #[test]
    fn uptime_reads_like_a_person_would_say_it() {
        assert_eq!(uptime_text(0), "0 minutes");
        assert_eq!(uptime_text(60_000), "1 minute");
        assert_eq!(uptime_text(8 * 60_000 + 59_999), "8 minutes");
        assert_eq!(uptime_text((5 * 60 + 12) * 60_000), "5 hours, 12 minutes");
        assert_eq!(uptime_text(61 * 60_000), "1 hour, 1 minute");
        assert_eq!(uptime_text((24 * 60 + 60) * 60_000), "1 day, 1 hour");
        assert_eq!(uptime_text(((9 * 24) + 4) * 3_600_000), "9 days, 4 hours");
    }

    #[test]
    fn gpu_scheduling_and_refresh_never_guess() {
        assert!(gpu_scheduling(Some(2), None).is_on());
        assert!(gpu_scheduling(Some(1), None).is_off());
        assert!(gpu_scheduling(None, None).is_unknown());
        assert!(gpu_scheduling(Some(7), None).is_unknown());
        assert!(variable_refresh(None, None).is_unknown());
        assert!(variable_refresh(Some(true), None).is_on());
        assert!(usb_suspend(Some(1), None).is_on() && usb_suspend(Some(0), None).is_off());
        assert!(wifi_power_saving(Some(0), None).is_off());
        assert!(wifi_power_saving(Some(1), None).is_on() && wifi_power_saving(Some(3), None).is_on());
        assert!(wifi_power_saving(Some(4), None).is_unknown(), "a value Windows doesn't have");
        assert!(wifi_power_saving(None, None).is_unknown());
    }
    #[test]
    fn hibernation_reads_its_switch_then_the_file() {
        assert!(hibernation(Some(1), None, Some(true), None).is_on());
        assert!(hibernation(None, Some(1), None, None).is_on(), "Windows' default counts when the switch isn't set");
        assert!(hibernation(Some(0), Some(1), Some(true), None).is_off());
        assert!(hibernation(Some(1), None, Some(false), None).is_off(), "no file, no hibernation");
        assert!(hibernation(None, None, Some(true), None).is_on());
        assert!(hibernation(Some(7), None, Some(true), None).is_unknown());
        assert!(hibernation(None, None, None, None).is_unknown());
        assert!(hibernation(Some(1), None, Some(true), Some("access denied")).is_unknown());
    }

}
