// SAMPLE "What will this change?" lines for the preview page. The app gets
// these from the Rust side (core/src/preview.rs and core/src/rules.rs), which
// reads each value from Windows. Here the "now" values are made up for the
// sample PC. Keep the settings and places in step with preview.rs.
import type { Fix, FixChange } from './types.js';
import { sizeWords } from './format.js';

const GAMEBAR = 'HKCU:\\Software\\Microsoft\\GameBar';
const HUB_POWER_BOX = 'Allow the computer to turn off this device to save power';
const GAMEDVR = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR';
const GAMECONFIG = 'HKCU:\\System\\GameConfigStore';
const GRAPHICS = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers';
const SESSION_POWER = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power';
const DO_CONFIG = 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Config';
const ACCESS = 'HKCU:\\Control Panel\\Accessibility';
const COPILOT_USER = 'HKCU:\\Software\\Policies\\Microsoft\\Windows\\WindowsCopilot';
const WINDOWS_AI_USER = 'HKCU:\\Software\\Policies\\Microsoft\\Windows\\WindowsAI';
const APP_PRIVACY = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy';
const EDGE_POLICY = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge';
const CHROME_POLICY = 'HKLM:\\SOFTWARE\\Policies\\Google\\Chrome';
const WINLOGON_USER = 'HKCU:\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon';
/** The sample's noisy apps by package family name, in catalog order. */
const SAMPLE_DENY = [
  'Microsoft.YourPhone_8wekyb3d8bbwe',
  'MicrosoftTeams_8wekyb3d8bbwe',
  'Clipchamp.Clipchamp_yxz26nhyzhsrt',
  'Microsoft.BingNews_8wekyb3d8bbwe',
  'Microsoft.MicrosoftSolitaireCollection_8wekyb3d8bbwe',
];
const VISUAL_FX = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects';
const WINDOW_METRICS = 'HKCU:\\Control Panel\\Desktop\\WindowMetrics';
const EXPLORER_ADVANCED = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced';
const DWM = 'HKCU:\\Software\\Microsoft\\Windows\\DWM';
const PERSONALIZE = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize';
const BACKGROUND_APPS = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications';
const SEARCH = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Search';
const CONTENT_DELIVERY = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager';
const ADVERTISING = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo';
const PRIVACY = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Privacy';
const DIRECTX_USER = 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences';
const MOUSE = 'HKCU:\\Control Panel\\Mouse';
const USB_SUBGROUP = '2a737441-1930-4402-8d77-b2bebba308a3';
const WIFI_SUBGROUP = '19cbb8fa-5279-450e-9fac-8a3d5fedd0c1';
const WIFI_POWER_SAVING = '12bbebe6-58d6-4636-95bb-3217ef867c1a';
const USB_SELECTIVE_SUSPEND = '48e6b7a6-50f5-4782-a5d4-53bb8f07e226';
const VIDEO_SUBGROUP = '7516b95f-f776-4464-8c53-06167f40cc99';
const VIDEO_IDLE = '3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e';

const NOT_SET = 'Not set (Windows default)';
const reg = (setting: string, path: string, name: string, now: string, next: string): FixChange =>
  ({ setting, place: `${path}\\${name}`, now, new: now === next ? `${next} (already)` : next });

/** Same as restart_for in preview.rs. */
export function sampleRestart(id: string): string | undefined {
  return ({
    windowed: 'Restart the game',
    vfx: 'Some parts show after you sign out',
    bgapps: 'Sign out and back in',
    widgets: 'Sign out and back in',
    startup: 'Next time Windows starts',
    hags: 'Restart your PC',
    'fast-startup': 'Next time you shut down',
    'delivery-opt': 'Restart your PC',
    'copilot-off': 'Sign out and back in',
    'recall-off': 'Sign out and back in',
    'store-bg-deny': 'Sign out and back in',
    'browser-bg': 'Close the browser',
    'restart-apps': 'Next time you sign out',
  } as Record<string, string>)[id];
}

/** The preview lines for one sample fix. `x3d` keeps Game DVR's main switch. */
export function sampleChanges(f: Fix, x3d = false): FixChange[] {
  const mb = (title: string) => /([\d,]+) MB/.exec(title)?.[1] ?? '0';
  switch (f.id) {
    case 'power':
      return [{ setting: 'Power plan in use', place: 'Power Options (powercfg /setactive)', now: 'Balanced (381b4222-f694-41f0-9685-ff5bb260df2e)', new: 'High performance (8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c)' }];
    case 'ultimate-plan':
      return [
        { setting: 'Power plans', place: 'Power Options (powercfg /duplicatescheme)', now: 'No Ultimate Performance plan', new: 'Ultimate Performance (added)' },
        { setting: 'Power plan in use', place: 'Power Options (powercfg /setactive)', now: 'Balanced (381b4222-f694-41f0-9685-ff5bb260df2e)', new: 'Ultimate Performance (added)' },
      ];
    case 'refresh':
      return [{ setting: 'Refresh rate', place: 'Main screen (Settings > Display > Advanced display)', now: '60 Hz', new: '144 Hz' }];
    case 'gamemode':
      return [
        reg('Game Mode', GAMEBAR, 'AutoGameModeEnabled', '0', '1'),
        reg('Game Mode (second switch)', GAMEBAR, 'AllowAutoGameMode', NOT_SET, '1'),
      ];
    case 'dvr':
      return [
        reg('Game Bar capture', GAMEDVR, 'AppCaptureEnabled', '1', '0'),
        reg('Background recording', GAMEDVR, 'HistoricalCaptureEnabled', '0', '0'),
        ...(x3d ? [] : [reg('Game DVR', GAMECONFIG, 'GameDVR_Enabled', '1', '0')]),
      ];
    case 'windowed':
      return [{ setting: 'Optimizations for windowed games', place: `${DIRECTX_USER}\\DirectXUserGlobalSettings`, now: NOT_SET, new: '"SwapEffectUpgradeEnable=1;"' }];
    case 'vfx':
      return [
        reg('Visual effects mode (3 = custom)', VISUAL_FX, 'VisualFXSetting', '0', '3'),
        reg('Animate windows', WINDOW_METRICS, 'MinAnimate', '"1"', '"0"'),
        reg('Taskbar animations', EXPLORER_ADVANCED, 'TaskbarAnimations', '1', '0'),
        reg('See-through selection box', EXPLORER_ADVANCED, 'ListviewAlphaSelect', '1', '0'),
        reg('Shadows under icon labels', EXPLORER_ADVANCED, 'ListviewShadow', '1', '0'),
        reg('Peek at the desktop', DWM, 'EnableAeroPeek', '1', '0'),
      ];
    case 'transparency':
      return [reg('Transparency effects', PERSONALIZE, 'EnableTransparency', '1', '0')];
    case 'bgapps':
      return [
        reg('Background apps', BACKGROUND_APPS, 'GlobalUserDisabled', NOT_SET, '1'),
        reg("Background apps (Settings' copy)", SEARCH, 'BackgroundAppGlobalToggle', NOT_SET, '0'),
      ];
    case 'widgets':
      // The sample runs without administrator, so the Start search policy
      // line (admin_targets in preview.rs) isn't shown.
      return [
        reg('Widgets on the taskbar', EXPLORER_ADVANCED, 'TaskbarDa', NOT_SET, '0'),
        reg('Web results in Start search', SEARCH, 'BingSearchEnabled', NOT_SET, '0'),
      ];
    case 'tips':
      return [
        reg('Suggestions in Start', CONTENT_DELIVERY, 'SystemPaneSuggestionsEnabled', '1', '0'),
        reg('Suggested apps in Start', CONTENT_DELIVERY, 'SubscribedContent-338388Enabled', '1', '0'),
        reg('Tips and tricks pop-ups', CONTENT_DELIVERY, 'SubscribedContent-338389Enabled', '1', '0'),
        reg('Tips about Windows', CONTENT_DELIVERY, 'SoftLandingEnabled', NOT_SET, '0'),
        reg('Suggested content in Settings', CONTENT_DELIVERY, 'SubscribedContent-353694Enabled', NOT_SET, '0'),
        reg('Suggested content in Settings (second switch)', CONTENT_DELIVERY, 'SubscribedContent-353696Enabled', NOT_SET, '0'),
        reg('Advertising ID', ADVERTISING, 'Enabled', '1', '0'),
        reg('Tailored experiences', PRIVACY, 'TailoredExperiencesWithDiagnosticDataEnabled', '1', '0'),
      ];
    case 'mouse':
      return [
        reg('Enhance pointer precision', MOUSE, 'MouseSpeed', '"1"', '"0"'),
        reg('Pointer speed-up, first step', MOUSE, 'MouseThreshold1', '"6"', '"0"'),
        reg('Pointer speed-up, second step', MOUSE, 'MouseThreshold2', '"10"', '"0"'),
      ];
    case 'usb-suspend':
      return [{ setting: 'USB selective suspend (plugged in)', place: `Power plan in use > USB settings (${USB_SUBGROUP} / ${USB_SELECTIVE_SUSPEND})`, now: 'On (1)', new: 'Off (0)' }];
    case 'wifi-power':
      return [{ setting: 'Wi-Fi power saving (plugged in)', place: `Power plan in use > Wireless Adapter Settings (${WIFI_SUBGROUP} / ${WIFI_POWER_SAVING})`, now: 'Medium Power Saving (2)', new: 'Maximum Performance (0)' }];
    case 'screen-off-battery':
      return [{ setting: 'Turn off the screen after (on battery)', place: `Power plan in use > Display > Turn off display after, on battery (${VIDEO_SUBGROUP} / ${VIDEO_IDLE})`, now: '15 minutes (900)', new: '5 minutes (300)' }];
    case 'usb-hub-power':
      // One line per hub, by its exact name (core/src/preview.rs usb_hub_lines).
      return [
        { setting: 'USB Root Hub (USB 3.0) on Controller 1', place: `Device Manager > USB Root Hub (USB 3.0) on Controller 1 > Power Management > ${HUB_POWER_BOX} (USB\\ROOT_HUB30\\4&1)`, now: 'Ticked (Windows may turn it off)', new: 'Unticked' },
        { setting: 'USB2.1 Hub on Controller 1', place: `Device Manager > USB2.1 Hub on Controller 1 > Power Management > ${HUB_POWER_BOX} (USB\\VID_05E3&PID_0610\\5&HUB)`, now: 'Ticked (Windows may turn it off)', new: 'Unticked' },
      ];
    case 'hags':
      return [reg('Hardware-accelerated GPU scheduling', GRAPHICS, 'HwSchMode', '1', '2')];
    case 'fast-startup':
      return [reg('Fast Startup', SESSION_POWER, 'HiberbootEnabled', '1', '0')];
    case 'delivery-opt':
      // Settings' copy isn't kept on the sample PC, so only this one shows.
      return [reg('Share updates with other PCs', DO_CONFIG, 'DODownloadMode', NOT_SET, '0')];
    case 'access-hotkeys':
      // Windows' usual saved switches: only the shortcut bit (4) goes.
      return [
        reg('Sticky Keys shortcut (press Shift five times)', `${ACCESS}\\StickyKeys`, 'Flags', '"510"', '"506"'),
        reg('Filter Keys shortcut (hold right Shift)', `${ACCESS}\\Keyboard Response`, 'Flags', '"126"', '"122"'),
        reg('Toggle Keys shortcut (hold Num Lock)', `${ACCESS}\\ToggleKeys`, 'Flags', '"62"', '"58"'),
      ];
    case 'copilot-off':
      return [reg('Older Copilot sidebar (your policy, as administrator)', COPILOT_USER, 'TurnOffWindowsCopilot', NOT_SET, '1')];
    case 'recall-off':
      return [reg('Recall snapshots (your policy, as administrator)', WINDOWS_AI_USER, 'DisableAIDataAnalysis', NOT_SET, '1')];
    case 'store-bg-deny':
      return [
        reg('Apps that may never run in the background (PC policy, as administrator)', APP_PRIVACY, 'LetAppsRunInBackground_ForceDenyTheseApps', NOT_SET, SAMPLE_DENY.join(', ')),
        reg('Let apps run in the background: you decide per app (PC policy)', APP_PRIVACY, 'LetAppsRunInBackground', NOT_SET, '0'),
      ];
    case 'browser-bg':
      return [
        reg('Edge startup boost (policy, as administrator)', EDGE_POLICY, 'StartupBoostEnabled', NOT_SET, '0'),
        reg('Edge keeps running after you close it (policy, as administrator)', EDGE_POLICY, 'BackgroundModeEnabled', NOT_SET, '0'),
        reg('Chrome keeps running after you close it (policy, as administrator)', CHROME_POLICY, 'BackgroundModeEnabled', NOT_SET, '0'),
      ];
    case 'restart-apps':
      return [reg('Restart apps after signing in', WINLOGON_USER, 'RestartApps', '1', '0')];
    case 'sched-tasks':
      return [{ setting: 'Each task you tick', place: 'Task Scheduler (its Enabled switch)', now: 'On', new: 'Off (nothing is deleted)' }];
    case 'startup':
      return [{ setting: 'Each app you tick', place: "Settings > Apps > Startup (Windows' StartupApproved list)", now: 'Starts with Windows', new: "Doesn't start with Windows" }];
    case 'temp':
      return [{ setting: 'Temp files older than 1 day', place: 'Your own temp folder (%TEMP%)', now: `${mb(f.title)} MB`, new: "Deleted (can't be undone)" }];
    case 'windows-temp':
      return [{ setting: 'Windows temp files older than 7 days', place: 'Windows\\Temp', now: sizeWords(f.bytes ?? 0), new: "Deleted (can't be undone)" }];
    case 'launcher-cache':
      return [
        { setting: 'Steam web cache, files older than 1 day', place: 'AppData\\Local\\Steam\\htmlcache', now: '540 MB', new: "Deleted (can't be undone)" },
        { setting: 'Epic Games web cache, files older than 1 day', place: 'AppData\\Local\\EpicGamesLauncher\\Saved\\webcache', now: '220 MB', new: "Deleted (can't be undone)" },
      ];
    case 'hibernate-off':
      return [
        { setting: 'Hibernation', place: 'powercfg /hibernate', now: 'On', new: 'Off' },
        { setting: 'Hibernation file', place: 'C:\\hiberfil.sys', now: '13 GB', new: 'Deleted by Windows (Undo makes it again)' },
        { setting: 'Fast Startup', place: 'Needs the hibernation file', now: 'On', new: 'Off' },
      ];
    case 'shader-cache':
      return [{ setting: 'Shader cache files older than 1 day', place: 'AppData\\Local: D3DSCache, NVIDIA\\DXCache, NVIDIA\\GLCache, AMD\\DxCache', now: `${mb(f.title)} MB`, new: "Deleted (can't be undone)" }];
    case 'crash-dumps':
      return [{ setting: 'Crash dumps older than 1 day', place: 'AppData\\Local\\CrashDumps', now: sizeWords(f.bytes ?? 0), new: "Deleted (can't be undone)" }];
    case 'recycle-bin':
      return [{ setting: 'Recycle Bin', place: "Every drive's Recycle Bin", now: `${sizeWords(f.bytes ?? 0)} in 214 items`, new: "Emptied (can't be undone)" }];
    default:
      return [];
  }
}

/** Gives each sample fix its preview lines and restart note, like a real scan. */
export function withPreview(fixes: Fix[], x3d = false): Fix[] {
  return fixes.map((f) => {
    if (f.infoOnly) return { ...f };
    const changes = sampleChanges(f, x3d);
    const restart = sampleRestart(f.id);
    return { ...f, ...(changes.length ? { changes } : {}), ...(restart ? { restart } : {}) };
  });
}
