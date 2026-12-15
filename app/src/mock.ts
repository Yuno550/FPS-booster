// SAMPLE DATA. Nothing here comes from your real PC yet.
// The checks and fixes copy the ones in fps-booster.ps1, so when we wire the
// real scan in, the UI already knows how to show them.
import { sampleLook } from './sampleLook.js';
import { samplePresets } from './samplePresets.js';
import { sampleDriverPanel } from './sampleDriver.js';
import { sampleUsb } from './sampleUsb.js';
import { sampleApps, sampleCost } from './sampleApps.js';
import { sampleDrives, sampleInstallers, sampleProcesses, sampleSsd, sampleVitals } from './sampleStorage.js';
import { withPreview } from './samplePreview.js';
import { sampleFpsRuns } from './sampleRuns.js';
import type { AppState, BackgroundNoise, ChangeRow, Check, Drift, Fix, GameHealth, GameProfile, GameResult, HistoryEntry, LiveStats } from './types.js';

/**
 * A "seeded" random number generator (mulberry32). Same seed = same numbers
 * every time, so charts don't jump around between page loads.
 */
function seededRandom(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const hoursAgo = (h: number): string => new Date(Date.now() - h * 3600_000).toISOString();

/** How each check was read, the same notes the Rust side gives
 *  (core/src/state.rs), so the preview shows the "How we checked" line too. */
const SAMPLE_SOURCES: Record<string, string> = {
  'Power plan': "Read from Windows' power settings",
  'Laptop power mode': "Read from Windows' power settings",
  'Battery saver': "Read from Windows' power settings",
  'USB power saving': "Read from Windows' power settings",
  'USB hub power saving': "Read from Device Manager's Power Management setting for each hub (root\\wmi MSPower_DeviceEnable)",
  'Wi-Fi power saving': 'Read from your active power plan: Wireless Adapter Settings > Power Saving Mode, plugged in',
  'Do Not Disturb': "Not read: Microsoft doesn't document where this setting is stored, so TweakHawk doesn't guess",
  'PC type': "Read from Windows' system info",
  Charger: "Read from Windows' system info",
  'GPU driver': "Read from Windows' hardware list",
  'Other GPU': "Read from Windows' hardware list",
  'RAM size': "Read from Windows' hardware list",
  'RAM speed': "Read from Windows' hardware list",
  'RAM channels': "Read from Windows' hardware list",
  'Startup apps': 'Read from your startup list',
  'Background CPU': 'Measured over 2 seconds',
  'Game overlays': "Read from Steam's settings file and the apps running now",
  'RGB and device apps': 'Measured over 2 seconds',
  'Disk space': 'Read from your drives',
  'Drive type': 'Read from your drives',
  'Temp files': 'Read from your drives',
  'Shader caches': 'Read from your drives',
  'Refresh rate': "Read from Windows' display settings",
  'Variable refresh': "Read from Windows' display settings",
  'PCIe lanes': "Read from the graphics card's driver",
  'Resizable BAR': "Read from the graphics card's driver",
  'GPU MSI mode': "Read from the graphics card's device settings in Windows (MSISupported)",
  'Memory Integrity': "Read from Windows' security status",
  Connection: 'Read from your network adapters',
  'Cable speed': 'Read from your network adapters',
  'Wi-Fi signal': "Read from Windows' Wi-Fi list",
  'Wi-Fi band': "Read from Windows' Wi-Fi list",
  'Game drives': 'Read from Steam, Epic and Xbox app libraries and your drives',
  'SSD headroom': 'Read from your drives and your Steam, Epic and Xbox app libraries',
  Hibernation: "Read from Windows' settings",
  'Game drive space': 'Read from Steam, Epic and Xbox app libraries and your drives',
  'CPU slowdowns': "Read from Windows' event log, last 7 days",
  'Scheduled updaters': 'Read from Task Scheduler',
  'Other optimizers': 'Read from your installed apps and the apps running now',
  'FACEIT and PawnIO': 'Read from your installed apps and the apps running now',
  'Anti-cheat: FACEIT': "Read from your installed apps and Windows' security status",
  'Page file': "Read from Windows' memory settings",
  'Graphics driver resets': "Read from Windows' event log",
  'Hardware errors': "Read from Windows' event log",
  'Secure Boot': "Read from Windows' boot settings",
  'RAM sticks': "Read from Windows' hardware list",
  Mouse: "Read live from Windows' mouse settings",
  'Game Mode': "Read from Windows' settings",
  'Game Bar capture': "Read from Windows' settings",
  'GPU scheduling': "Read from Windows' settings",
  'Visual effects': "Read from Windows' settings",
  'Windowed games': "Read from Windows' settings",
  Widgets: "Read from Windows' settings",
  'Tips and ads': "Read from Windows' settings",
  'Fast Startup': "Read from Windows' settings",
  'Delivery Optimization': "Read from Windows' settings",
  'Accessibility shortcuts': 'Read live from Windows (SystemParametersInfo)',
  Copilot: 'Windows default: allowed (no policy set)',
  Recall: 'Windows default: allowed (no policy set)',
  'Preinstalled apps': 'Read from your Store app list and the apps running now',
  'Store apps in background': "Read from your Store app list and the PC's background apps policy",
  'Browsers in background': 'Browser default: on (no policy set)',
  'Restart apps': "Read from Windows' settings",
  'Xbox mode': 'Read from your Windows version. Windows keeps no switch TweakHawk can read for Xbox mode',
  Uptime: "Read live from Windows' uptime counter",
};

/** Adds the "How we checked" note to sample checks that don't have one. */
export function withSources(checks: Check[]): Check[] {
  return checks.map((c) => (c.source || !SAMPLE_SOURCES[c.area] ? c : { ...c, source: SAMPLE_SOURCES[c.area] }));
}

export const sampleChecks: Check[] = withSources([
  { area: 'PC type', status: 'info', detail: 'Desktop PC with NVIDIA GeForce RTX 3060 12 GB', penalty: 0 },
  { area: 'Power plan', status: 'warn', detail: 'Balanced is active', penalty: 8, tip: 'Switch to High performance (fix available)' },
  { area: 'Game Mode', status: 'bad', detail: 'Off', penalty: 10, state: { kind: 'off' }, tip: 'Turn it on so Windows puts your game first (fix available)' },
  { area: 'Game Bar capture', status: 'warn', detail: 'Capture is enabled', penalty: 4, state: { kind: 'on' }, tip: 'Turn it off if you record with something else (fix available)' },
  { area: 'Refresh rate', status: 'bad', detail: 'Your screen runs at 60 Hz but can do 144 Hz', penalty: 10, tip: 'Switch to the top rate (fix available)' },
  { area: 'GPU scheduling', status: 'good', detail: 'Hardware-accelerated GPU scheduling is on', penalty: 0, state: { kind: 'on' } },
  { area: 'GPU driver', status: 'warn', detail: 'NVIDIA GeForce RTX 3060, driver is 7 months old', penalty: 8, tip: "A newer driver is likely out. Get it from NVIDIA. After an update, each game's first runs rebuild shaders and can hitch." },
  { area: 'RAM size', status: 'good', detail: '16 GB installed', penalty: 0 },
  { area: 'RAM speed', status: 'warn', detail: 'DDR4 at 2133 MT/s, the default speed, so XMP or EXPO is likely off', penalty: 6, tip: 'If your RAM box says a higher speed: Turn on XMP (Intel) or EXPO (AMD) in your BIOS yourself. TweakHawk never touches the BIOS.' },
  { area: 'RAM channels', status: 'good', detail: 'Two sticks, dual channel', penalty: 0 },
  { area: 'RAM sticks', status: 'good', detail: '2 matching sticks: DIMM1: 8 GB at 2133 MT/s, DIMM2: 8 GB at 2133 MT/s', penalty: 0 },
  { area: 'Page file', status: 'good', detail: 'Windows manages its size', penalty: 0 },
  { area: 'Graphics driver resets', status: 'good', detail: 'None in the last 7 days', penalty: 0 },
  { area: 'Hardware errors', status: 'good', detail: 'None in the last 7 days', penalty: 0 },
  { area: 'Secure Boot', status: 'info', detail: 'Off (UEFI)', penalty: 0, tip: "Some games' anti-cheat needs Secure Boot (Battlefield 6 does). It's turned on in your PC's UEFI settings, so TweakHawk doesn't change it. If a game asks for it, follow your PC or motherboard maker's guide." },
  { area: 'Startup apps', status: 'warn', detail: '6 apps start with Windows: Discord, Steam, Spotify, Epic...', penalty: 4, tip: 'Disable the ones you can open yourself (fix available)' },
  { area: 'Background CPU', status: 'good', detail: 'Quiet. Top: chrome 3%', penalty: 0 },
  { area: 'Widgets', status: 'warn', detail: 'Widgets and web results in Start search are on', penalty: 2, tip: 'Turn off (fix available)' },
  { area: 'Tips and ads', status: 'warn', detail: 'Windows tips, suggested apps or the advertising ID are on', penalty: 1, tip: 'Turn off (fix available)' },
  { area: 'Other optimizers', status: 'info', detail: 'Found: Razer Cortex', penalty: 0, tip: "TweakHawk never changes, closes or removes these. Two tools that change the same settings can undo each other's changes, and Drift Guard may then show changes TweakHawk didn't make. If you keep one, turn off its game tweaks while you test TweakHawk's" },
  { area: 'Game overlays', status: 'warn', detail: "3 stacked: Steam overlay, NVIDIA overlay, RivaTuner (RTSS). Couldn't tell for: Discord overlay", penalty: 0, tip: "Each overlay hooks into the game to draw on top of it, and stacking them can hurt your 1% lows. Turn off the ones you don't use in their own settings. Steam overlay: Steam > Settings > In game > Enable the Steam Overlay while in-game. NVIDIA overlay: NVIDIA App > Settings > Features > NVIDIA Overlay (GeForce Experience: Settings > General > In-Game Overlay). RivaTuner (RTSS): RivaTuner Statistics Server (tray icon) > Show On-Screen Display: Off. Check this one too: Discord overlay: Discord > User Settings > Game Overlay > Enable in-game overlay. TweakHawk never blocks, renames or changes overlay files and never closes apps, so online anti-cheat stays safe." },
  { area: 'RGB and device apps', status: 'info', detail: '2 running at once: iCUE, lghub', penalty: 0, tip: 'TweakHawk never closes these. Game mode lowers the priority of the common ones while you play, and your lighting and fans keep working.' },
  { area: 'Visual effects', status: 'warn', detail: 'Animations and shadows are on', penalty: 3, tip: 'Set to best performance (fix available)' },
  { area: 'Windowed games', status: 'warn', detail: 'Optimizations for windowed games are off', penalty: 2, state: { kind: 'off' }, tip: 'Lowers input lag in borderless and windowed games (fix available)' },
  { area: 'Variable refresh', status: 'unknown', detail: "Couldn't verify: not set, so Windows uses its own default", penalty: 0, state: { kind: 'unknown', reason: "Couldn't verify: not set, so Windows uses its own default" }, source: 'Not set' },
  { area: 'Disk space', status: 'good', detail: '212 GB free of 931 GB (23%)', penalty: 0 },
  { area: 'Drive type', status: 'good', detail: 'Windows is on an SSD', penalty: 0 },
  { area: 'Game drives', status: 'warn', detail: 'On a hard drive (HDD): D: (Steam, 9 games)', penalty: 4, tip: "Hard drives load slowly and can stutter in big open-world games. Move the games you play most to an SSD: Steam, Epic and the Xbox app each have a Move option for a game. TweakHawk doesn't move games" },
  { area: 'SSD headroom', status: 'good', detail: 'Your SSDs with Windows or games have at least 15% free', penalty: 0 },
  { area: 'Game drive space', status: 'good', detail: 'Room for updates: D: 640 GB free', penalty: 0 },
  { area: 'Memory Integrity', status: 'info', detail: 'On', penalty: 0, tip: 'A Windows security feature. TweakHawk only shows it and never changes it' },
  {
    area: 'Anti-cheat: FACEIT',
    status: 'warn',
    detail: 'Not ready: Secure Boot (off). Ready: TPM 2.0, VBS, IOMMU, Memory Integrity.',
    penalty: 0,
    tip: "Secure Boot is a setting in your PC's UEFI (BIOS). Your PC or motherboard maker's guide shows how to turn it on. FACEIT's support pages say this (checked Dec 2026). TweakHawk only reads these and never changes them. It will never tell you to turn off Memory Integrity, VBS or Secure Boot.",
  },
  { area: 'PCIe lanes', status: 'good', detail: 'x16, PCIe 1.0 now (up to 4.0, it slows down when idle)', penalty: 0 },
  { area: 'GPU MSI mode', status: 'good', detail: 'On: the card uses MSI interrupts', penalty: 0, state: { kind: 'on' } },
  { area: 'Resizable BAR', status: 'info', detail: 'Off', penalty: 0, tip: "Your card supports it. It's a BIOS setting, and TweakHawk never changes the BIOS (steps in Fixes)" },
  { area: 'Connection', status: 'info', detail: 'Online on Wi-Fi', penalty: 0, tip: 'An Ethernet cable gives steadier ping. If lag spikes when someone streams or downloads, turn on SQM or QoS in your router' },
  { area: 'Wi-Fi signal', status: 'good', detail: 'Strong enough (-58 dBm)', penalty: 0 },
  { area: 'Wi-Fi band', status: 'good', detail: 'On 5 GHz', penalty: 0 },
  { area: 'CPU slowdowns', status: 'good', detail: 'Windows logged no firmware slowdown of the CPU in the last 7 days', penalty: 0 },
  { area: 'Scheduled updaters', status: 'info', detail: '2 updaters run on a schedule: Google Update, Microsoft Edge Update', penalty: 0, tip: "Each one can start while you play and cause a hitch while it checks or downloads. If one keeps lining up with hitches in an fps test, you can turn its task off in Fixes (optional), and Undo turns it back on. That app may then only update when you open it" },
  { area: 'Temp files', status: 'info', detail: '1,840 MB of old temp files', penalty: 0, tip: 'Cleanup frees disk space. It does not raise fps by itself.' },
  { area: 'Shader caches', status: 'info', detail: '612 MB saved by your games', penalty: 0, tip: "Games keep the shaders they build here, so they don't build them again mid-match. It isn't junk, so TweakHawk doesn't offer it as a cleanup. If one game stutters every time, even after a few runs, Advanced fixes can reset it. On NVIDIA, Shader Cache Size in Graphics mode > Driver settings keeps more of them. The NVIDIA App can also rebuild them after a driver update before you play: Global Settings > Shader Cache > Auto Shader Compilation (beta)." },
  { area: 'Mouse', status: 'info', detail: 'Enhance pointer precision is on', penalty: 0, state: { kind: 'on' }, tip: 'It changes how far the pointer moves with how fast you move. Many players aim more evenly with it off (fix available).' },
  { area: 'USB power saving', status: 'info', detail: 'USB selective suspend is on', penalty: 0, state: { kind: 'on' }, tip: 'Windows can put USB devices to sleep. If your mouse, headset or controller cuts out, turning this off can help (fix available).' },  { area: 'Fast Startup', status: 'info', detail: 'Fast Startup is on', penalty: 0, state: { kind: 'on' }, tip: "Shut down saves Windows' core and drivers to disk so your PC starts faster. Restart always does a full, clean start. You can turn it off in Fixes (optional)." },
  { area: 'USB hub power saving', status: 'warn', detail: 'Windows may turn off 2 hubs your mouse or keyboard is on: USB Root Hub (USB 3.0) on Controller 1 and USB2.1 Hub on Controller 1', penalty: 0, state: { kind: 'on' }, tip: "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. If your mouse or keyboard cuts out or is slow to wake, unticking it can help (fix available, optional, needs admin)." },
  { area: 'Wi-Fi power saving', status: 'info', detail: 'Wi-Fi power saving is on while plugged in (Medium Power Saving)', penalty: 0, state: { kind: 'on' }, tip: "Your Wi-Fi adapter can doze between packets to save power, which can make ping jumpy in online games. It doesn't change fps (fix available)." },
  { area: 'Do Not Disturb', status: 'unknown', detail: "Couldn't verify: Windows doesn't say where it keeps this switch", penalty: 0, state: { kind: 'unknown', reason: "Couldn't verify: Windows doesn't say where it keeps this switch" }, tip: 'To stop pop-ups while you play: Settings > System > Notifications > Turn on do not disturb automatically > When playing a game.' },
  { area: 'Hibernation', status: 'info', detail: 'On. Its file, hiberfil.sys, takes 13 GB', penalty: 0, state: { kind: 'on' }, tip: "Hibernation saves what's open to disk so the PC can power off and pick up where it was. Fast Startup uses the same file. If you never hibernate this desktop, turning it off frees that space (fix available, optional)." },
  { area: 'Uptime', status: 'info', detail: 'Running for 9 days, 4 hours, as Windows counts it', penalty: 0, tip: "With Fast Startup on, Shut down doesn't fully restart Windows: it saves Windows' core and drivers and loads them back, so this keeps counting. Restart gives a clean start, or turn off Fast Startup in Fixes." },
  { area: 'Delivery Optimization', status: 'info', detail: 'Sharing updates with PCs on your local network', penalty: 0, state: { kind: 'on' }, tip: 'Windows can upload parts of updates and Store apps it downloaded to other PCs. Turning sharing off stops those uploads, and Windows Update keeps working, downloading straight from Microsoft. You can turn it off in Fixes (optional).' },
  { area: 'Accessibility shortcuts', status: 'info', detail: 'Sticky Keys, Filter Keys and Toggle Keys can switch on from the keyboard mid-game', penalty: 0, state: { kind: 'on' }, tip: 'Pressing Shift five times, or holding right Shift or Num Lock, can open an Accessibility box mid-game. You can turn off just the shortcuts in Fixes (optional). The features stay in Settings > Accessibility > Keyboard.' },
  { area: 'Copilot', status: 'info', detail: 'The older Copilot sidebar is allowed', penalty: 0, state: { kind: 'on' }, tip: "You can turn the older sidebar off in Fixes (optional). The new Copilot app doesn't follow this setting. To remove it, go to Settings > Apps > Installed apps." },
  { area: 'Preinstalled apps', status: 'info', detail: 'Found: Phone Link, Microsoft Teams (free), Microsoft Clipchamp, Microsoft News and 1 more', penalty: 0, tip: "See what each one does under Background noise. If you don't use one, remove it yourself in Settings > Apps > Installed apps. TweakHawk never removes apps." },
  { area: 'Store apps in background', status: 'info', detail: 'Phone Link, Microsoft Teams (free), Microsoft Clipchamp, Microsoft News and Microsoft Solitaire Collection can run in the background', penalty: 0, state: { kind: 'on' }, tip: 'They use RAM even when you never open them. You can keep them from running in the background in Fixes (optional).' },
  { area: 'Browsers in background', status: 'info', detail: 'Edge and Chrome can keep running after you close them', penalty: 0, state: { kind: 'on' }, tip: 'It stays in memory to open faster. You can turn that off in Fixes (optional).' },
  { area: 'Restart apps', status: 'info', detail: 'Apps you left open come back after you sign in', penalty: 0, state: { kind: 'on' }, tip: 'They start before your game and use RAM. You can turn this off in Fixes (optional), or in Settings > Accounts > Sign-in options.' },
  { area: 'Xbox mode', status: 'info', detail: "Windows doesn't say whether Xbox mode is on", penalty: 0, state: { kind: 'unknown', reason: "Windows doesn't say whether it's on here" }, tip: 'To check it yourself, go to Settings > Gaming > Xbox mode. Microsoft turns it on a few PCs at a time, so it may not show yet. TweakHawk never turns hidden Windows features on or off.' },
  { area: 'Recall', status: 'info', detail: 'Recall is installed and allowed to save snapshots', penalty: 0, state: { kind: 'on' }, tip: "Recall only saves snapshots if you turned it on in Settings > Privacy & security > Recall & snapshots. You can stop it saving them in Fixes (optional). Windows then deletes the snapshots it has, and Undo can't bring those back." },
]);

/** Same rule as the script: start at 100 and take off each penalty. */
export function scoreFrom(checks: Check[]): number {
  const lost = checks.reduce((sum, c) => sum + c.penalty, 0);
  return Math.max(0, Math.min(100, 100 - lost));
}

export const sampleFixes: Fix[] = withPreview([
  { id: 'power', title: 'Switch power plan to High performance', why: 'Keeps your CPU at full speed instead of slowing down mid-game.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 8, selected: true },
  { id: 'ultimate-plan', title: 'Add and use the Ultimate Performance plan', why: 'Windows has a hidden power plan that keeps the CPU and other parts from napping between frames. It uses more power at idle and makes the PC run warmer. Undo switches back to your plan and removes the added one.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'refresh', title: 'Set your screen to 144 Hz', why: 'It runs at 60 Hz now, so you only see 60 frames a second however many your PC makes.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 10, selected: true },
  { id: 'gamemode', title: 'Turn on Windows Game Mode', why: 'Windows gives your game priority and pauses update installs while you play.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 10, selected: true },
  { id: 'dvr', title: 'Turn off Xbox Game Bar capture', why: 'Stops background recording. Win+Alt+R recording stops working until you undo.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: true },
  { id: 'windowed', title: 'Turn on optimizations for windowed games', why: 'Borderless and windowed games get lower input lag, like fullscreen. Restart the game to see it.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
  { id: 'vfx', title: 'Visual effects: best performance', why: 'Turns off window animations and shadows. Sign out and back in to see it.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 3, selected: true },
  { id: 'transparency', title: 'Turn off transparency effects', why: 'Makes the taskbar and menus solid. Saves a little GPU work.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 1, selected: true },
  { id: 'startup', title: 'Choose startup apps to disable (6 found)', why: 'Fewer apps in the background means more CPU and RAM for games. You pick each one.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: false,
    apps: [
      { id: 'HKCU|Discord', name: 'Discord', command: 'Discord\\Update.exe --processStart Discord.exe', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
      { id: 'HKCU|Steam', name: 'Steam', command: 'Steam\\steam.exe -silent', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
      { id: 'HKCU|Spotify', name: 'Spotify', command: 'Spotify\\Spotify.exe --autostart', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
      { id: 'HKCU|EpicGamesLauncher', name: 'EpicGamesLauncher', command: 'Epic Games\\Launcher\\EpicGamesLauncher.exe -silent', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
      { id: 'HKCU|Teams', name: 'Teams', command: 'Microsoft\\Teams\\ms-teams.exe', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
      { id: 'HKLM|Logi Options', name: 'Logi Options', command: 'Logitech\\LogiOptions.exe', needsAdmin: true, usuallySafe: false, noisy: false, selected: false },
    ] },
  { id: 'sched-tasks', title: 'Choose scheduled tasks to turn off (3 found)', why: "Other apps' tasks that start on their own (when you sign in, every day, every hour) can begin in the middle of a game. You pick each one, and none is picked for you. An updater keeps its app safe, so only turn one off if you'll update that app yourself. Undo turns them back on.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false,
    tasks: [
      { id: '\\GoogleUpdateTaskMachineUA', name: 'GoogleUpdateTaskMachineUA', folder: '\\', program: 'C:\\Program Files (x86)\\Google\\Update\\GoogleUpdate.exe', when: 'At set times', updater: 'Google Update', selected: false },
      { id: '\\MicrosoftEdgeUpdateTaskMachineCore', name: 'MicrosoftEdgeUpdateTaskMachineCore', folder: '\\', program: 'C:\\Program Files (x86)\\Microsoft\\EdgeUpdate\\MicrosoftEdgeUpdate.exe', when: 'When you sign in, Every day', updater: 'Microsoft Edge Update', selected: false },
      { id: '\\Vendor\\Helper Daily', name: 'Helper Daily', folder: '\\Vendor\\', program: 'C:\\Program Files\\Vendor\\helper.exe', when: 'Every day', selected: false },
    ] },
  { id: 'bgapps', title: 'Stop Store apps running in the background', why: 'Saves RAM and CPU. Some Store apps (Mail, Phone Link) may stop sending notifications.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 1, selected: false },
  { id: 'widgets', title: 'Turn off Widgets and web results in Start search', why: 'Widgets and its web views stop waking up in the background. Start search still finds your apps, files and settings.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
  { id: 'tips', title: 'Turn off Windows tips, suggestions and ads', why: "Stops tips pop-ups, suggested apps in Start and the advertising ID. Your own switches only. Windows services and updates aren't touched.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 1, selected: true },
  { id: 'mouse', title: 'Turn off Enhance pointer precision', why: 'The pointer then moves the same distance however fast you move the mouse, so your aim stays even. It changes how the mouse feels on the desktop too.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'usb-suspend', title: 'Turn off USB selective suspend', why: 'Stops Windows putting USB devices to sleep, which can stop a mouse, headset or controller cutting out.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'usb-hub-power', title: 'Stop Windows turning off your mouse/keyboard USB hub', why: "Unticks \"Allow the computer to turn off this device to save power\" in Device Manager, only on the USB hubs your mouse, keyboard or receiver is on. That can stop them cutting out or waking up slowly. The hubs use a little more power. It's a separate switch from USB selective suspend and stays the same in every power plan. Undo ticks it again.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'wifi-power', title: 'Set Wi-Fi to Maximum Performance when plugged in', why: "Keeps your Wi-Fi adapter awake, which can steady ping in online games. Uses a little more power. It doesn't change fps.", risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'fast-startup', title: 'Turn off Fast Startup', why: 'Shut down will then fully restart Windows and your drivers, the same as Restart does. Your PC may take a few seconds longer to start. Hibernation itself stays as it is.', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'hibernate-off', title: 'Turn off Hibernation (Free 13 GB)', why: 'Windows deletes hiberfil.sys and the Hibernate option goes away. Fast Startup needs that file, so it goes off too, and Shut down then fully restarts Windows. Sleep still works. Undo turns hibernation back on, and Windows makes the file again.', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'delivery-opt', title: 'Stop sharing Windows updates with other PCs', why: 'Windows stops uploading parts of updates and Store apps to other PCs. Windows Update keeps working and downloads straight from Microsoft. No Windows service is changed.', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'access-hotkeys', title: 'Turn off the Sticky, Filter and Toggle Keys shortcuts', why: 'Stops Shift five times, or holding right Shift or Num Lock, from opening an Accessibility box mid-game. Only the shortcuts change: the features stay in Settings > Accessibility > Keyboard, and any you have on are left alone.', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'copilot-off', title: 'Turn off the older Copilot sidebar', why: 'Sets your own Turn off Windows Copilot policy. The new Copilot app ignores it: to remove that app, go to Settings > Apps > Installed apps. Undo needs administrator too.', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'recall-off', title: 'Stop Recall saving snapshots', why: "Sets your own policy so Recall stops saving snapshots. Windows also deletes the snapshots it already saved, and Undo can't bring those back. Recall itself stays installed. Undo needs administrator too.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'store-bg-deny', title: 'Keep preinstalled Store apps from running in the background', why: "Adds Phone Link, Microsoft Teams (free), Microsoft Clipchamp, Microsoft News and Microsoft Solitaire Collection to the PC's list of apps that may never run in the background. Apps already on the list stay, and the apps stay installed and open as normal. Windows Settings will say some settings are managed by your organization. Phone Link stops showing phone notifications until you open it. Undo needs administrator too.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'browser-bg', title: 'Stop Edge and Chrome running after you close them', why: "Sets the browser's own policies so it closes fully and doesn't start early with Windows. It may open a moment slower. The browser will say it's managed by your organization. A value a policy already set is left alone. Undo needs administrator too.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'restart-apps', title: "Don't reopen apps after you sign in", why: "Apps you left open won't start again by themselves after a restart, so they don't take RAM before your game. Same as Settings > Accounts > Sign-in options.", risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'temp', title: 'Clean 1,840 MB of old temp files', bytes: 1_840 * 1_048_576, why: 'Only files older than 1 day in your own temp folder. Frees space, but this one can\'t be undone.', risk: 'moderate', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'windows-temp', title: 'Clean 1.1 GB of old Windows temp files', bytes: 1_181_116_006, why: "Only files older than 7 days in Windows' own Temp folder, the same rule Disk Cleanup uses. Installers and updates leave these behind. Frees space, not fps, and this one can't be undone.", risk: 'moderate', undoable: false, needsAdmin: true, infoOnly: false, gain: 0, selected: false },
  { id: 'shader-cache', title: 'Reset GPU shader caches (612 MB)', bytes: 612 * 1_048_576, why: "Only if one game stutters every time, even after a few runs. Every game rebuilds its shaders afterwards and stutters for a while. Deletes files older than 1 day in DirectX's, NVIDIA's and AMD's cache folders. Close your games first. Can't be undone.", risk: 'risky', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'launcher-cache', title: 'Clear 760 MB of launcher web caches', bytes: 760 * 1_048_576, why: "Only files older than 1 day in Steam's and Epic Games's built-in browser cache (store pages, news, chat images). Each launcher rebuilds it, so its pages may load a little slower once. Your games, logins and settings aren't touched. Frees space, not fps, and this one can't be undone. Discord is open, so its cache is skipped.", risk: 'moderate', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
  { id: 'crash-dumps', title: 'Delete 410 MB of old crash dumps', why: "Copies of an app's memory that Windows saved when one of your apps crashed, for its makers to debug. Only files older than 1 day in your own CrashDumps folder. Frees space, not fps, and this one can't be undone.", risk: 'moderate', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: false, bytes: 410 * 1_048_576 },
  { id: 'recycle-bin', title: 'Empty the Recycle Bin (2.4 GB)', why: "Deletes everything in the Recycle Bin on every drive, for good. Look inside it first: you can't get these files back afterwards. You tick a second box with the size to say yes, and it's left as it is if more goes in before Apply. Frees space, not fps.", risk: 'moderate', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: false, bytes: 2_576_980_378 },
  { id: 'driver', title: 'Update your GPU driver', why: 'Your driver is about 7 months old. New drivers often fix stutter in new games.', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: true, gain: 8, howTo: 'Download it from your GPU maker (NVIDIA app, AMD Adrenalin or Intel Arc). TweakHawk never downloads drivers for you.', selected: false },
  { id: 'rebar', title: 'Turn on Resizable BAR in BIOS', why: "It lets the CPU reach all of the card's memory at once. How much it helps depends on the game.", risk: 'risky', undoable: true, needsAdmin: true, infoOnly: true, gain: 0, howTo: 'Update your BIOS and graphics driver first. Restart, open BIOS (often the Del or F2 key), turn on Above 4G Decoding and Re-Size BAR Support (some AMD boards call it Smart Access Memory), save and exit. Windows has to start in UEFI mode, with CSM off. TweakHawk never changes the BIOS.', selected: false },
  { id: 'xmp', title: 'Turn on XMP in BIOS', why: 'Your RAM runs at its slow default speed. XMP (or EXPO on AMD) runs it at the speed on the box.', risk: 'risky', undoable: true, needsAdmin: true, infoOnly: true, gain: 6, howTo: 'Restart, open BIOS (often the Del or F2 key), find XMP or EXPO, pick Profile 1, save and exit. If the PC won\'t start, clearing CMOS puts it back.', selected: false },
]);

/** Background apps the sample's Game mode calms (home.gm.sampleOn says 4). */
export const SAMPLE_CALMED = 4;

/** Sample lines for Settings > History in the preview, newest first, in the
 *  shape history.rs gives them. Put back is offered on the newest line for a
 *  setting while its original is still saved. */
export const sampleChanges: ChangeRow[] = [
  { at: '2026-11-29T19:42:10Z', kind: 'driver', key: 'nv-latency', name: 'Low Latency Mode', before: 'Off', after: 'On', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-29T19:40:03Z', kind: 'preset', key: 'balanced', name: 'Balanced preset', before: 'Your own driver settings', after: 'Balanced preset', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-29T19:31:55Z', kind: 'fix', key: 'gamemode', name: 'Turn on Windows Game Mode', before: 'AutoGameModeEnabled: 0', after: 'AutoGameModeEnabled: 1', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-29T19:31:55Z', kind: 'fix', key: 'mouse', name: 'Turn off Enhance pointer precision', before: 'MouseSpeed: "1"', after: 'MouseSpeed: "0"', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-29T19:31:55Z', kind: 'fix', key: 'usb-suspend', name: 'Turn off USB selective suspend', before: 'As it was', after: "Didn't work, nothing changed", status: 'failed', source: 'app', canPutBack: false },
  { at: '2026-11-28T21:05:12Z', kind: 'fix', key: 'dvr', name: 'Turn off Xbox Game Bar capture', before: 'AppCaptureEnabled: 0', after: 'AppCaptureEnabled: 1', status: 'put-back', source: 'app', canPutBack: false },
  { at: '2026-11-28T20:58:40Z', kind: 'fix', key: 'dvr', name: 'Turn off Xbox Game Bar capture', before: 'AppCaptureEnabled: 1', after: 'AppCaptureEnabled: 0', status: 'applied', source: 'script', canPutBack: false },
];

/** The sample Background noise card. The app reads it from Windows. */
export function sampleNoise(): BackgroundNoise {
  return {
    count: 23,
    top: [
      { name: 'chrome', ramMb: 1480, cpu: 2.1 },
      { name: 'Discord', ramMb: 410, cpu: 0.6 },
      { name: 'steamwebhelper', ramMb: 360, cpu: 0.4 },
      { name: 'msedgewebview2', ramMb: 290, cpu: 0.3 },
      { name: 'iCUE', ramMb: 180, cpu: 0.5 },
    ],
    sources: [
      { id: 'widgets', apps: ['Widgets', 'msedgewebview2'], fix: 'widgets' },
      { id: 'cloud', apps: ['OneDrive'], fix: null },
      { id: 'storeApps', apps: ['Phone Link', 'Microsoft Teams (free)'], fix: 'store-bg-deny' },
      { id: 'tips', apps: [], fix: 'tips' },
      { id: 'overlays', apps: ['Discord', 'NVIDIA Overlay', 'RTSS'], fix: null },
      { id: 'rgb', apps: ['iCUE', 'lghub'], fix: null },
    ],
    overlays: [
      { id: 'steam', name: 'Steam overlay', state: { kind: 'on' }, source: "Read from Steam's own settings file", toggle: 'Steam > Settings > In game > Enable the Steam Overlay while in-game' },
      { id: 'discord', name: 'Discord overlay', state: { kind: 'unknown', reason: "Couldn't verify: Discord keeps this switch inside its own app, which TweakHawk doesn't read" }, source: 'Seen running now', toggle: 'Discord > User Settings > Game Overlay > Enable in-game overlay' },
      { id: 'nvidia', name: 'NVIDIA overlay', state: { kind: 'on' }, source: 'Seen running now', toggle: 'NVIDIA App > Settings > Features > NVIDIA Overlay (GeForce Experience: Settings > General > In-Game Overlay)' },
      { id: 'rtss', name: 'RivaTuner (RTSS)', state: { kind: 'on' }, source: 'Seen running now', toggle: 'RivaTuner Statistics Server (tray icon) > Show On-Screen Display: Off' },
    ],
    // Same words as core/src/bloat.rs. Running ones first, biggest first.
    bloat: [
      { id: 'Microsoft.YourPhone', name: 'Phone Link', what: "Shows your phone's texts, calls and photos on the PC. It keeps running to stay in sync.", running: true, ramMb: 186, backgroundBlocked: false },
      { id: 'MicrosoftTeams', name: 'Microsoft Teams (free)', what: 'The free, personal Teams chat app. Not Teams for work or school.', running: true, ramMb: 142, backgroundBlocked: false },
      { id: 'Clipchamp.Clipchamp', name: 'Microsoft Clipchamp', what: 'A video editor that came with Windows.', running: false, ramMb: null, backgroundBlocked: false },
      { id: 'Microsoft.BingNews', name: 'Microsoft News', what: 'A news reader. It can fetch stories in the background.', running: false, ramMb: null, backgroundBlocked: false },
      { id: 'Microsoft.MicrosoftSolitaireCollection', name: 'Microsoft Solitaire Collection', what: 'Card games, with ads unless you pay.', running: false, ramMb: null, backgroundBlocked: false },
    ],
  };
}

const sampleGames: GameResult[] = [
  { game: 'Fortnite', before: { avg: 112, low1: 64 }, after: { avg: 131, low1: 88 } },
  { game: 'Valorant', before: { avg: 248, low1: 141 }, after: { avg: 281, low1: 176 } },
  { game: 'Counter-Strike 2', before: { avg: 164, low1: 87 }, after: { avg: 189, low1: 112 } },
  { game: 'Roblox', before: { avg: 138, low1: 72 }, after: { avg: 160, low1: 101 } },
  { game: 'Apex Legends', before: { avg: 96, low1: 58 }, after: { avg: 109, low1: 74 } },
];

function sampleHistory(): HistoryEntry[] {
  return [
    { date: hoursAgo(24 * 22), score: 49, fixesApplied: 0, note: 'First scan' },
    { date: hoursAgo(24 * 18), score: 58, fixesApplied: 2, note: 'Power plan, Game Mode' },
    { date: hoursAgo(24 * 12), score: 63, fixesApplied: 1, note: 'Game Bar capture' },
    { date: hoursAgo(24 * 6), score: 61, fixesApplied: 0, note: 'New startup apps found' },
    { date: hoursAgo(2), score: 47, fixesApplied: 0, note: 'Windows update reset Game Mode' },
  ];
}

/**
 * Frame times in milliseconds for the before/after chart.
 * 1000 / fps = how long one frame takes. Spikes are stutters.
 */
export function frameTimes(result: GameResult, which: 'before' | 'after', count = 120): number[] {
  const nums = result[which];
  const rand = seededRandom(result.game.length * 97 + (which === 'after' ? 7 : 3));
  const base = 1000 / nums.avg;
  const spike = 1000 / nums.low1;
  return Array.from({ length: count }, () => {
    const r = rand();
    if (r > 0.93) return spike * (0.95 + rand() * 0.35);
    return base * (0.88 + rand() * 0.24);
  });
}

// ---- Live stats (fake sensor readings that wiggle once a second) ----

export const LIVE_POINTS = 60;
const liveRand = seededRandom(42);

function walk(prev: number, min: number, max: number, step: number): number {
  const next = prev + (liveRand() - 0.5) * step;
  return Math.max(min, Math.min(max, next));
}

function makeLive(): LiveStats {
  const live: LiveStats = { cpu: [24], gpu: [38], ramUsed: [7.4], ramTotal: 16, cpuTemp: [52], gpuTemp: [57] };
  for (let i = 1; i < LIVE_POINTS; i++) nextLive(live, false);
  return live;
}

/** Adds one new reading to every series and drops the oldest one. */
export function nextLive(live: LiveStats, gameMode: boolean): void {
  const push = (arr: number[], value: number) => {
    arr.push(value);
    if (arr.length > LIVE_POINTS) arr.shift();
  };
  const last = (arr: number[]) => arr[arr.length - 1];
  // In game mode the sample pretends a game is running: GPU busy, CPU a bit busier.
  push(live.cpu, walk(last(live.cpu), gameMode ? 35 : 8, gameMode ? 78 : 45, 14));
  push(live.gpu, walk(last(live.gpu), gameMode ? 80 : 15, gameMode ? 99 : 60, 16));
  push(live.ramUsed, walk(last(live.ramUsed), gameMode ? 6.2 : 6.8, gameMode ? 10.5 : 9.6, 0.5));
  push(live.cpuTemp, walk(last(live.cpuTemp), 44, gameMode ? 79 : 66, 3));
  push(live.gpuTemp, walk(last(live.gpuTemp), 46, gameMode ? 76 : 64, 3));
}

/** Preview-only health line for a saved game: Game Mode on, Efficiency
 *  Mode read only while the game runs, and the fullscreen flag when the
 *  profile adds it. */
export function sampleGameHealth(g: GameProfile, running: boolean): GameHealth {
  return {
    exe: g.exe,
    gameMode: { state: 'on', reason: null },
    efficiency: { state: running ? 'normal' : 'notRunning', reason: null },
    compat: { state: g.fullscreenOff ? 'flags' : 'none', reason: null },
    flags: g.fullscreenOff ? ['DISABLEDXMAXIMIZEDWINDOWEDMODE'] : [],
  };
}

export function initialState(): AppState {
  return {
    route: 'home',
    real: false,
    isAdmin: false,
    twoGpus: false,
    busy: null,
    notice: null,
    gameModeNote: '',
    gameModeCounts: null,
    ignoreNews: null,
    knownGood: null,
    drift: null,
    driftOpen: false,
    own: { ramMb: 148, cpu: 0.3, processes: 5 },
    noise: sampleNoise(),
    welcome: true,
    howToOpen: false,
    navOpen: false,
    howToStep: 0,
    applyConfirm: null,
    applyBanner: null,
    gameMode: false,
    pc: {
      name: 'DESKTOP-SAMPLE',
      kind: 'Desktop PC',
      os: 'Windows 11 Home 24H2',
      windows: '26100.7623',
      cpu: 'Intel Core i5-12400F',
      gpu: 'NVIDIA GeForce RTX 3060 12 GB',
      ram: '16 GB DDR4 (2 × 8 GB)',
      storage: '1 TB NVMe SSD',
    },
    lastScan: { date: hoursAgo(2), score: scoreFrom(sampleChecks) },
    scan: { phase: 'done', found: sampleChecks.map((c) => ({ ...c })) },
    showAllChecks: false,
    showHomeMore: false,
    showAllProblems: false,
    fixes: sampleFixes.map((f) => ({ ...f })),
    presets: structuredClone(samplePresets),
    openPreset: '',
    samplePc: 'desktop',
    reportText: '',
    drafts: { profileExe: '', profilePreset: 'maxfps', fpsGame: '', fpsSeconds: 60, fpsName: '', sharePaste: '' },
    startup: null,
    startupAsk: false,
    share: { text: '', open: false, preview: null },
    activeProfile: '',
    openGuide: '',
    openPreview: [],
    // A sample chip: Game Bar capture was applied before and is offered again.
    fixResults: { dvr: { result: 'applied', at: Date.UTC(2026, 10, 28, 15) } },
    fixQuery: '',
    fixFilter: 'all',
    notOfferedOpen: false,
    needsRecovery: false,
    gpuChoices: [],
    // An older game the sample set, so Presets shows the list with Put back.
    compatChoices: [{ path: 'C:\\Games\\Older Game\\oldgame.exe', flags: ['DISABLEDXMAXIMIZEDWINDOWEDMODE'] }],
    settingsArea: 'general',
    update: { phase: 'idle', offer: null, error: '', progress: null, checkedAt: '', dismissed: false },
    updatedTo: '',
    changes: null,
    changesError: '',
    battery: null,
    batteryError: '',
    wake: null,
    wakeError: '',
    storageSense: null,
    storageSenseError: '',
    gameHealth: null,
    gameHealthError: '',
    advancedOpen: false,
    presentMon: null,
    fpsRuns: sampleFpsRuns(),
    compare: { a: '', b: '' },
    fpsTest: 'idle',
    bench: { phase: 'done', progress: 100, game: 0 },
    games: sampleGames,
    history: sampleHistory(),
    settings: {
      startWithWindows: false,
      closeToTray: false,
      scanOnLaunch: true,
      restorePoint: false,
      applyReminder: true,
      gameModeCalmApps: true,
      gameModePowerPlan: true,
      gameModeStopWallpaper: false,
      tempUnit: 'C',
      reduceMotion: false,
      gameStrip: false,
      gameStripCorner: 'topRight',
      profiles: [],
      language: 'en',
      ignoredChecks: [],
      checkUpdates: true,
      lastUpdateCheck: '',
      seenVersion: '',
      splashVersion: '',
    },
    live: makeLive(),
    usb: { phase: 'done', report: sampleUsb(), before: null, checkedAt: hoursAgo(0), error: '' },
    look: { phase: 'done', report: sampleLook(), error: '', busy: null, note: null },
    apps: { phase: 'done', report: sampleApps(), cost: sampleCost(), error: '', busy: null, confirm: null, note: null, done: [] },
    storage: { drives: sampleDrives(), drive: 'C:', progress: null, view: null, busy: false, error: '' },
    status: { netUp: [], netDown: [], vitals: sampleVitals(0), processes: sampleProcesses(0, 'ram'), sort: 'ram', ssd: sampleSsd(), ssdError: '', crashes: null, crashesError: '' },
    sweep: { phase: 'done', list: sampleInstallers(), picked: [], confirm: false, busy: false, error: '', note: null },
    cleanupOpen: false,
    driver: { phase: 'done', panel: sampleDriverPanel(samplePresets.vendor, samplePresets.maxRefreshHz), error: '', busyKey: '' },
    lowEnd: false,
  };
}

/** Preview only: how the Drift Banner looks when Windows turns Game Mode
 *  and Game Bar capture back after you saved your known-good setup. */
export function sampleDrift(savedAt: number): Drift {
  return {
    savedAt,
    items: [
      { area: 'Game Mode', was: 'On', now: 'Off (after a Windows update)' },
      { area: 'Game Bar capture', was: 'Background recording is off', now: 'Background recording is on' },
      { area: 'GPU driver', was: 'Version 566.36', now: 'Version 560.94, an older one' },
    ],
    fixes: ['gamemode', 'dvr'],
    explainOnly: 1,
  };
}
