//! Registry places FrameForge reads or changes, written the script's way
//! (`HKCU:\...`). Kept here so the fix list, the "What will this change?"
//! preview and the Windows code all name the same places.

pub const GAMEBAR: &str = r"HKCU:\Software\Microsoft\GameBar";
pub const GAMEDVR: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR";
/// Group Policy for Game Bar capture (AllowGameDVR). Read only, never written.
pub const GAMEDVR_POLICY_MACHINE: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR";
pub const GAMEDVR_POLICY_USER: &str = r"HKCU:\Software\Policies\Microsoft\Windows\GameDVR";
pub const GAMECONFIG: &str = r"HKCU:\System\GameConfigStore";
pub const GRAPHICS: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers";
pub const VISUAL_FX: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects";
pub const WINDOW_METRICS: &str = r"HKCU:\Control Panel\Desktop\WindowMetrics";
pub const EXPLORER_ADVANCED: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
pub const DWM: &str = r"HKCU:\Software\Microsoft\Windows\DWM";
pub const PERSONALIZE: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const BACKGROUND_APPS: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications";
/// The Settings app's own "Let apps run in the background" switch keeps a
/// second copy here, so both are set together.
pub const SEARCH: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Search";
/// Windows' tips, suggested apps and "suggested content" switches.
pub const CONTENT_DELIVERY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
/// The advertising ID apps can read.
pub const ADVERTISING: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
/// "Tailored experiences": tips and offers based on diagnostic data.
pub const PRIVACY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy";
/// Your own Explorer policies. Only administrators can write under
/// HKCU\Software\Policies, so FrameForge only sets this when it runs as one.
pub const EXPLORER_POLICY: &str = r"HKCU:\Software\Policies\Microsoft\Windows\Explorer";
/// DirectX's own settings, where Settings > Graphics keeps "Optimizations
/// for windowed games" and each game's graphics card choice.
pub const DIRECTX_USER: &str = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
pub const DIRECTX_GLOBAL: &str = "DirectXUserGlobalSettings";
/// Mouse settings, where "Enhance pointer precision" lives.
pub const MOUSE: &str = r"HKCU:\Control Panel\Mouse";
/// AMD's 3D V-Cache driver, which parks the slower cores in games. Read only.
pub const X3D_DRIVER: &str = r"HKLM:\SYSTEM\CurrentControlSet\Services\amd3dvcache";
/// Fast Startup's switch (HiberbootEnabled: 1 = on, 0 = off). The one
/// machine-wide value the "Turn off Fast Startup" fix changes.
pub const SESSION_POWER: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power";
/// Group Policy's "Require use of fast startup" (HiberbootEnabled: 1 =
/// required). When set to 1 it wins over SESSION_POWER. Read only, never written.
pub const SYSTEM_POLICY: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\System";
/// Delivery Optimization's download mode, three places, checked in this
/// order. The Group Policy one (Microsoft's documented place) wins and is
/// only ever read. Settings is the copy the Settings app may keep, Config is
/// the machine-wide one the optional fix sets. Neither of those two is in
/// Microsoft's docs, so a real PC has to confirm Windows follows them.
/// https://learn.microsoft.com/en-us/windows/deployment/do/waas-delivery-optimization-reference
pub const DO_POLICY: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
pub const DO_SETTINGS: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings";
pub const DO_CONFIG: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config";
/// Hibernation's own switches (HibernateEnabled, HibernateEnabledDefault).
/// Read only, never written.
pub const POWER_CONTROL: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power";
/// Memory Integrity's on/off switch. Only read, never written.
pub const MEMORY_INTEGRITY: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";

/// Power plan setting groups and settings (from `powercfg /query`).
pub const USB_SUBGROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
/// USB selective suspend: 0 = disabled, 1 = enabled.
pub const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
