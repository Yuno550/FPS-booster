//! Registry places TweakHawk reads or changes, written the script's way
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
/// HKCU\Software\Policies, so TweakHawk only sets this when it runs as one.
pub const EXPLORER_POLICY: &str = r"HKCU:\Software\Policies\Microsoft\Windows\Explorer";
/// DirectX's own settings, where Settings > Graphics keeps "Optimizations
/// for windowed games" and each game's graphics card choice.
pub const DIRECTX_USER: &str = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
/// Your own per-program compatibility flags, the same line Windows' own
/// Properties > Compatibility tab writes. One value per program, named by
/// its full path, holding words like "~ DISABLEDXMAXIMIZEDWINDOWEDMODE".
pub const APPCOMPAT_LAYERS: &str = r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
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
/// only ever read. Settings is the copy the Settings app keeps (in the
/// Network Service account), Config is the machine-wide one the optional fix
/// sets. Neither of those two is in Microsoft's docs, so a real PC has to
/// confirm Windows follows them.
/// https://learn.microsoft.com/en-us/windows/deployment/do/waas-delivery-optimization-reference
pub const DO_POLICY: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
/// Where Windows Settings keeps "Allow downloads from other PCs": the
/// Network Service account's own registry (S-1-5-20), since Delivery
/// Optimization runs as that account. Not under HKLM, where TweakHawk looked
/// before Dec 5 and never found it.
pub const DO_SETTINGS: &str = r"HKU:\S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings";
/// The old (wrong) place, kept only so Undo can still read older backups.
pub const DO_SETTINGS_OLD: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings";
pub const DO_CONFIG: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config";
/// The three keyboard shortcuts Accessibility keeps (Sticky Keys: Shift five
/// times; Filter Keys: hold right Shift 8 seconds; Toggle Keys: hold Num
/// Lock 5 seconds). Each keeps its switches as a decimal number in Flags
/// (REG_SZ). Microsoft documents the bits (STICKYKEYS, FILTERKEYS,
/// TOGGLEKEYS) but not this registry place, so the fix also asks Windows
/// through SystemParametersInfo, which is the documented way.
/// https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-stickykeys
pub const ACCESS_STICKY: &str = r"HKCU:\Control Panel\Accessibility\StickyKeys";
pub const ACCESS_FILTER: &str = r"HKCU:\Control Panel\Accessibility\Keyboard Response";
pub const ACCESS_TOGGLE: &str = r"HKCU:\Control Panel\Accessibility\ToggleKeys";
/// "Turn off Windows Copilot" (TurnOffWindowsCopilot: 1 = off). The machine
/// policy wins and is only ever read; the optional fix sets your own one.
/// Microsoft notes the new Copilot app ignores it.
/// https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-windowsai#turnoffwindowscopilot
pub const COPILOT_POLICY_MACHINE: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot";
pub const COPILOT_POLICY_USER: &str = r"HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot";
/// Recall's policies: DisableAIDataAnalysis (1 = no snapshots saved, and
/// Windows deletes the ones it has) for the PC or your account, and
/// AllowRecallEnablement (0 = Recall removed) for the PC. The machine ones
/// win and are only ever read; the optional fix sets your own
/// DisableAIDataAnalysis.
/// https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-windowsai#disableaidataanalysis
pub const WINDOWS_AI_POLICY_MACHINE: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
pub const WINDOWS_AI_POLICY_USER: &str = r"HKCU:\Software\Policies\Microsoft\Windows\WindowsAI";
/// The PC's "Let Windows apps run in the background" policy:
/// LetAppsRunInBackground (0 = you decide per app, 1 = every app may,
/// 2 = no app may) and its list of apps that may never run in the
/// background (LetAppsRunInBackground_ForceDenyTheseApps, package family
/// names). The optional Store background fix only adds to that list.
/// https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-privacy
pub const APP_PRIVACY: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";
/// Microsoft Edge and Google Chrome policies (StartupBoostEnabled,
/// BackgroundModeEnabled). The optional browser fix only writes a value
/// that isn't there yet, and never one another policy set.
/// https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/startupboostenabled
/// https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/backgroundmodeenabled
/// https://chromeenterprise.google/policies/#BackgroundModeEnabled
pub const EDGE_POLICY: &str = r"HKLM:\SOFTWARE\Policies\Microsoft\Edge";
pub const CHROME_POLICY: &str = r"HKLM:\SOFTWARE\Policies\Google\Chrome";
/// Where Windows finds an installed program by its file name. Read only,
/// to see whether Edge or Chrome is installed.
pub const APP_PATHS_MACHINE: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
pub const APP_PATHS_USER: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths";
/// Your sign-in settings. RestartApps: 1 = apps you left open come back
/// after you sign in, 0 or not set = they don't (Windows' default). This is
/// the value behind Settings > Accounts > Sign-in options > Automatically
/// save my restartable apps; real-PC test item 66 confirms it.
pub const WINLOGON_USER: &str = r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
/// The Store apps installed for you, one key per package full name. Only
/// ever listed.
pub const APP_PACKAGES: &str = r"HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
/// Windows' own version facts: CurrentBuildNumber, UBR (the update
/// revision, the part after the dot) and EditionID. Read only.
pub const WINDOWS_VERSION: &str = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
/// Hibernation's own switches (HibernateEnabled, HibernateEnabledDefault).
/// Read only, never written.
pub const POWER_CONTROL: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power";
/// NTFS file-system switches (NtfsDisableDeleteNotify: 0 = TRIM on, 1 = off).
/// Backed up before `ssd-trim` runs `fsutil behavior set DisableDeleteNotify 0`,
/// so Undo can restore the original value.
pub const FILE_SYSTEM: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem";
/// Memory Integrity's on/off switch. Only read, never written.
pub const MEMORY_INTEGRITY: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";

/// Power plan setting groups and settings (from `powercfg /query`).
pub const USB_SUBGROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
/// USB selective suspend: 0 = disabled, 1 = enabled.
pub const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
/// Power Options > PCI Express > Link State Power Management (ASPM):
/// 0 = Off, 1 = Moderate power savings, 2 = Maximum power savings.
/// Plugged in (AC) only; battery (DC) is never changed.
pub const PCIE_SUBGROUP: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
pub const PCIE_ASPM: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";
pub const PCIE_ASPM_MAX: u32 = 2;
/// Power Options > Wireless Adapter Settings, and its Power Saving Mode:
/// 0 Maximum Performance, 1 Low, 2 Medium, 3 Maximum Power Saving.
pub const WIFI_SUBGROUP: &str = "19cbb8fa-5279-450e-9fac-8a3d5fedd0c1";
pub const WIFI_POWER_SAVING: &str = "12bbebe6-58d6-4636-95bb-3217ef867c1a";
/// The highest Power Saving Mode value Windows has.
pub const WIFI_POWER_SAVING_MAX: u32 = 3;
/// Power Options > Display (SUB_VIDEO), and "Turn off display after"
/// (VIDEOIDLE), in seconds, 0 = never. Read on battery and plugged in; only
/// the on-battery value is ever written (the screen-off-battery fix).
/// https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/display-settings-display-idle-timeout
/// https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options
pub const VIDEO_SUBGROUP: &str = "7516b95f-f776-4464-8c53-06167f40cc99";
pub const VIDEO_IDLE: &str = "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e";
/// Power Options > Sleep (SUB_SLEEP), and "Sleep after" (STANDBYIDLE), in
/// seconds, 0 = never. Only read, never written.
/// https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/sleep-settings-sleep-idle-timeout
pub const SLEEP_SUBGROUP: &str = "238c9fa8-0aad-41ed-83f4-97be242c8f20";
pub const SLEEP_IDLE: &str = "29f6c1db-86da-48c5-9fdb-f2b67b1f44da";
