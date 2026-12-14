// SAMPLE PCs for the preview page, so you can see what the scan says on a
// gaming laptop or a laptop with built-in graphics. Made by running the real
// Rust rules (core/src/rules.rs) on made-up readings, then trimming the
// checks a blank sample can't fill in. Regenerate rather than hand-edit.
import { samplePresets } from './samplePresets.js';
import { withPreview } from './samplePreview.js';
import type { Check, Fix, PresetsInfo } from './types.js';

export interface SamplePc {
  label: string;
  checks: Check[];
  fixes: Fix[];
  kind: string;
  device: 'desktop' | 'laptop' | 'gamingLaptop';
  twoGpus: boolean;
  builtIn: boolean;
  cpu: string;
  gpu: string;
  ram: string;
  presets: PresetsInfo;
}

export const samplePcs: Record<string, SamplePc> = {
  gaming: {
    label: 'Gaming laptop on battery',
    cpu: 'Intel Core i7-13650HX (20 threads)',
    gpu: 'NVIDIA GeForce RTX 4060 Laptop GPU',
    ram: '16 GB DDR5 (2 × 8 GB)',
    checks: [
      { area: "Power plan", status: 'bad', detail: "Balanced is active, CPU may clock down mid-game", penalty: 15, tip: "Switch to High performance (fix available)" },
      { area: "Game Mode", status: 'good', detail: "On", penalty: 0 },
      { area: "Game Bar capture", status: 'warn', detail: "Capture is enabled", penalty: 4, tip: "Turn off Game Bar capture if you record with something else (fix available)" },
      { area: "GPU scheduling", status: 'warn', detail: "Supported but off", penalty: 3, tip: "Some games run smoother with it on and some stutter more. Try it under Try it and test in Fixes, and compare." },
      { area: "GPU driver", status: 'good', detail: "NVIDIA GeForce RTX 4060 Laptop GPU, driver 560.94 (83 days old)", penalty: 0 },
      { area: "Other GPU", status: 'info', detail: "Intel(R) UHD Graphics", penalty: 0 },
      { area: "RAM size", status: 'good', detail: "16 GB installed", penalty: 0 },
      { area: "RAM speed", status: 'info', detail: "DDR5 at 4800 MT/s (laptops usually can't change this)", penalty: 0 },
      { area: "Refresh rate", status: 'bad', detail: "Your screen runs at 60 Hz but can do 144 Hz", penalty: 10, tip: "Switch to the top rate (fix available)" },
      { area: "PC type", status: 'info', detail: "Gaming laptop with NVIDIA GeForce RTX 4060 Laptop GPU", penalty: 0, tip: "Gaming laptop advice is on: plug in to play, and make games use the graphics card" },
      { area: "Charger", status: 'bad', detail: "Running on battery (64% left)", penalty: 15, tip: "On battery the graphics chip gets much less power, and NVIDIA's Battery Boost can cap games at 30 fps. Plug in the charger to play" },
      { area: "Connection", status: 'info', detail: "Online on Wi-Fi", penalty: 0, tip: "An Ethernet cable gives steadier ping. If lag spikes when someone streams or downloads, turn on SQM or QoS in your router" },
      { area: "Game overlays", status: 'good', detail: "One on: Steam overlay", penalty: 0, source: "Read from Steam's settings file and the apps running now", tip: "Not stacked. If you don't use it, turn it off in its own settings. Steam overlay: Steam > Settings > In game > Enable the Steam Overlay while in-game. TweakHawk never blocks, renames or changes overlay files and never closes apps, so online anti-cheat stays safe." },
      { area: "Visual effects", status: 'warn', detail: "Animations and shadows are on", penalty: 2, tip: "Matters most on weaker PCs (fix available)" },
      { area: "Windowed games", status: 'warn', detail: "Optimizations for windowed games are off", penalty: 2, tip: "Lowers input lag in borderless and windowed games (fix available)" },
      { area: "USB power saving", status: 'info', detail: "USB selective suspend is on", penalty: 0, tip: "Windows can put USB devices to sleep. If your mouse, headset or controller cuts out, turning this off can help (fix available)." },
      { area: "USB hub power saving", status: 'info', detail: "Windows may turn off the hub your mouse or keyboard is on: USB Root Hub (USB 3.0) on Controller 1", penalty: 0, state: { kind: 'on' }, source: "Read from Device Manager's Power Management setting for each hub (root\\wmi MSPower_DeviceEnable)", tip: "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. On a laptop TweakHawk leaves it as it is, so sleep (Modern Standby) and battery life aren't affected." },
      { area: "Wi-Fi power saving", status: 'info', detail: "Wi-Fi power saving is on while plugged in (Maximum Power Saving)", penalty: 0, state: { kind: 'on' }, tip: "Your Wi-Fi adapter can doze between packets to save power, which can make ping jumpy in online games. It doesn't change fps (fix available)." },
    ],
    fixes: withPreview([
      { id: "power", title: "Switch power plan to High performance", why: "Keeps your CPU at full speed instead of saving power. On a laptop this drains the battery faster.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 15, selected: true },
      { id: "refresh", title: "Set your screen to 144 Hz", why: "It runs at 60 Hz now, so you only see 60 frames a second however many your PC makes.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 10, selected: true },
      { id: "dvr", title: "Turn off Xbox Game Bar capture", why: "Stops background recording. Win+Alt+R recording stops working until you undo.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: true },
      { id: "windowed", title: "Turn on optimizations for windowed games", why: "Borderless and windowed games get lower input lag, like fullscreen. Restart the game to see it.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
      { id: "vfx", title: "Visual effects: best performance", why: "Turns off window animations, taskbar animations and shadows. Sign out and back in to see it.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
      { id: "transparency", title: "Turn off transparency effects", why: "Makes the taskbar and menus solid. Saves a little GPU work.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 1, selected: false },
      { id: "usb-suspend", title: "Turn off USB selective suspend", why: "Stops Windows putting USB devices to sleep while plugged in, which can stop a mouse or headset cutting out. Uses a little more power.", risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
      { id: "wifi-power", title: "Set Wi-Fi to Maximum Performance when plugged in", why: "Keeps your Wi-Fi adapter awake while plugged in, which can steady ping in online games. On battery Windows still saves power. It doesn't change fps.", risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
      { id: "screen-off-battery", title: "Turn off the screen after 5 minutes on battery", why: "Makes a charge last longer: the screen turns off after 5 minutes of no use on battery. Plugged in, and when the PC sleeps, stay as they are. It doesn't change fps.", risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: false },
      { id: "hags", title: "Try hardware-accelerated GPU scheduling", why: "Your graphics card hands its own work queue to the GPU. Some games run smoother and some stutter more: it depends on your card, its driver and the game. Restart your PC, play the same game as before, and Undo if it feels worse.", risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 3, selected: false, trial: true },
      { id: "charger", title: "Plug in the charger to play", why: "Laptops slow down on battery to make it last, so games run worse until you plug in.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 15, howTo: "Plug in the charger, then check again. If fps is still low, look for a power mode in your laptop's own app and pick Performance.", selected: false },
      { id: "laptop-gpu", title: "Make games use your graphics card", why: "Gaming laptops have two graphics chips. Windows sometimes runs a game on the slower built-in one.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 0, howTo: "Open Settings > System > Display > Graphics, pick your game (or add it with Browse), choose Options > High performance, then Save. If your laptop's own app (like Armoury Crate, Legion Space, OMEN Gaming Hub or Alienware Command Center) has a dGPU, Ultimate or Discrete mode, turning it on sends every frame straight to the screen for a few more fps and less lag. It needs a restart and uses more battery.", selected: false },
      { id: "laptop-mode", title: "Turn on your laptop's performance mode", why: "Most gaming laptops ship in a quiet mode that holds the CPU and graphics back.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 0, howTo: "Open your laptop's own app (like Armoury Crate, Legion Space, OMEN Gaming Hub, MSI Center or Alienware Command Center), plug in, and pick Performance or Turbo. Keep the vents clear: a hot laptop slows itself down.", selected: false },
    ]),
    kind: "Gaming laptop", device: 'gamingLaptop', builtIn: false, twoGpus: true,
    presets: {
      gpu: "NVIDIA GeForce RTX 4060 Laptop GPU", vendor: 'nvidia', features: ["Reflex", "DLSS", "Frame Generation"], refreshHz: 60, maxRefreshHz: 144, canApply: true, builtIn: false, cannotApply: "", recommended: "balanced", reason: "Low latency, with a cap just under your 144 Hz screen so it stays smooth and cooler.",
      presets: [
        { id: "maxfps", name: "Most fps", summary: "Lowest latency and the most frames. For shooters and slower PCs. Some tearing is possible.",
          auto: [{ label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
          { label: "Power management mode", value: "Prefer maximum performance", why: "Keeps GPU clocks up instead of dropping them between frames. Uses more power, even on the desktop.", source: "NVIDIA Control Panel help", key: "nv-power", place: "NVIDIA driver, global profile (setting 0x1057EB71)" },
          { label: "Low Latency Mode", value: "On", why: "Keeps at most one frame waiting for the GPU, which cuts lag when the GPU is busy. Games with Reflex replace this automatically.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
          { label: "Texture filtering quality", value: "High performance", why: "The fastest texture setting. The difference is small but free.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
          { label: "Vertical sync", value: "Off", why: "V-Sync makes frames wait for the screen. Off is fastest, but you may see tearing.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
          { label: "Max Frame Rate", value: "No cap", why: "Every frame the GPU can make. Turn on Reflex in the game to keep latency low.", source: "NVIDIA system latency guide", key: "nv-cap", place: "NVIDIA driver, global profile (setting 0x10835002)" },
          { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
          inGame: [
          { label: "NVIDIA Reflex", value: "On + Boost", why: "The biggest latency cut you can get. Boost also keeps clocks up when the CPU is the limit.", source: "NVIDIA system latency guide" },
          { label: "DLSS Super Resolution", value: "Performance", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
          { label: "DLSS Frame Generation", value: "Off", why: "Adds made-up frames between real ones. Looks smoother but adds some latency. Needs Hardware-accelerated GPU scheduling on.", source: "NVIDIA system latency guide" },
          { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
          { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
        { id: "balanced", name: "Balanced", summary: "Low latency with a frame cap just under your refresh rate. Smooth, cooler and quieter.",
          auto: [{ label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
          { label: "Low Latency Mode", value: "On", why: "Keeps at most one frame waiting for the GPU, which cuts lag when the GPU is busy. Games with Reflex replace this automatically.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
          { label: "Texture filtering quality", value: "Quality", why: "NVIDIA's default, a good middle.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
          { label: "Vertical sync", value: "Use the 3D application setting", why: "Each game decides. The frame cap below stops most tearing on G-SYNC screens.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
          { label: "Max Frame Rate", value: "141 fps", why: "3 under your refresh rate, so G-SYNC never switches off and the GPU never piles up frames.", source: "Blur Busters G-SYNC 101", key: "nv-cap", place: "NVIDIA driver, global profile (setting 0x10835002)" },
          { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
          inGame: [
          { label: "NVIDIA Reflex", value: "On", why: "The biggest latency cut you can get, in every game that has it.", source: "NVIDIA system latency guide" },
          { label: "DLSS Super Resolution", value: "Balanced or Quality", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
          { label: "DLSS Frame Generation", value: "Off in shooters, on in single-player", why: "Adds made-up frames between real ones. Looks smoother but adds some latency. Needs Hardware-accelerated GPU scheduling on.", source: "NVIDIA system latency guide" },
          { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
          { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
        { id: "quality", name: "Best looks", summary: "Sharper textures and no tearing. For single-player games. A little more latency.",
          auto: [{ label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
          { label: "Low Latency Mode", value: "Off (the game decides)", why: "Left to the game, so Frame Generation and Reflex work as designed.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
          { label: "Texture filtering quality", value: "High quality", why: "The sharpest textures, for a small fps cost.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
          { label: "Vertical sync", value: "On", why: "No tearing. With G-SYNC, driver V-Sync on and in-game V-Sync off is the setup Blur Busters measured as best.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
          { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
          inGame: [
          { label: "NVIDIA Reflex", value: "On", why: "The biggest latency cut you can get, in every game that has it.", source: "NVIDIA system latency guide" },
          { label: "DLSS Super Resolution", value: "Quality, or DLAA if you have fps to spare", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
          { label: "DLSS Frame Generation", value: "On", why: "Adds made-up frames between real ones. Looks smoother but adds some latency. Needs Hardware-accelerated GPU scheduling on.", source: "NVIDIA system latency guide" },
          { label: "In-game V-Sync", value: "Off (the driver does it now)", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" }] },
      ],
    },
  },
  // Written from the rule texts in core/src/rules.rs (the tests in
  // tests/views-test.mjs check the X3D wording stays in step).
  x3d: {
    label: 'Ryzen X3D desktop',
    cpu: 'AMD Ryzen 9 7950X3D 16-Core Processor (32 threads)',
    gpu: 'NVIDIA GeForce RTX 4070 SUPER',
    ram: '32 GB DDR5 (2 × 16 GB)',
    checks: [
      { area: "Power plan", status: 'good', detail: "Balanced is active, which AMD's X3D driver needs", penalty: 0 },
      { area: "Game Mode", status: 'good', detail: "On", penalty: 0 },
      { area: "X3D driver", status: 'warn', detail: "AMD 3D V-Cache driver not found", penalty: 5, tip: "It comes with AMD's chipset driver, which you install yourself (steps in Fixes)" },
      { area: "Game Bar capture", status: 'warn', detail: "Capture is enabled", penalty: 4, tip: "Turn off Game Bar capture if you record with something else (fix available)" },
      { area: "GPU scheduling", status: 'good', detail: "Hardware-accelerated GPU scheduling is on", penalty: 0 },
      { area: "GPU driver", status: 'good', detail: "NVIDIA GeForce RTX 4070 SUPER, driver 566.36 (41 days old)", penalty: 0 },
      { area: "RAM size", status: 'good', detail: "32 GB installed", penalty: 0 },
      { area: "RAM speed", status: 'warn', detail: "DDR5 at 4800 MT/s, the default speed, so XMP or EXPO is likely off", penalty: 6, tip: "If your RAM box says a higher speed: Turn on XMP (Intel) or EXPO (AMD) in your BIOS yourself. TweakHawk never touches the BIOS." },
      { area: "Refresh rate", status: 'bad', detail: "Your screen runs at 60 Hz but can do 144 Hz", penalty: 10, tip: "Switch to the top rate (fix available)" },
      { area: "Screen max", status: 'warn', detail: "Your screen lists 165 Hz, but Windows only offers 144 Hz", penalty: 6, tip: "Usually the cable or port: use DisplayPort or an HDMI 2.0 or newer cable, in a port on the graphics card. Some screens also need a high refresh or overclock option on in their own menu" },
      { area: "Variable refresh", status: 'info', detail: "Windows' variable refresh rate for games is off. Your screen's range is 48 to 165 Hz.", penalty: 0, tip: "To try it: Settings > System > Display > Graphics > Change default graphics settings > Variable refresh rate. G-SYNC or FreeSync also needs to be on in the NVIDIA or AMD app" },
      { area: "Memory Integrity", status: 'info', detail: "On", penalty: 0, tip: "A Windows security feature. TweakHawk only shows it and never changes it" },
      { area: "PC type", status: 'info', detail: "Desktop PC with NVIDIA GeForce RTX 4070 SUPER", penalty: 0 },
      { area: "PCIe lanes", status: 'warn', detail: "Your graphics card runs on 8 of its 16 lanes (x8, PCIe 1.0 now (up to 4.0, it slows down when idle))", penalty: 4, tip: "It may be in a smaller slot, or sharing lanes with an M.2 drive (steps in Fixes)" },
      { area: "Resizable BAR", status: 'good', detail: "On", penalty: 0 },
      { area: "GPU MSI mode", status: 'warn', detail: "Off: the card uses older line-based interrupts", penalty: 0, state: { kind: 'off' }, tip: "Your card can use MSI, the newer way it tells the CPU it needs attention. Graphics drivers normally turn it on when they install, so a clean reinstall of your graphics driver usually sets it. TweakHawk never changes device settings" },
      { area: "Game drives", status: 'good', detail: "Your games are on SSDs: D:", penalty: 0, tip: "DirectStorage: ready on D: (NVMe SSD on Windows 11). Only the few games built for it use it, and it speeds up loading, not fps." },
      { area: "Connection", status: 'good', detail: "Online with a cable", penalty: 0 },
      { area: "Game overlays", status: 'good', detail: "None on", penalty: 0, source: "Read from Steam's settings file and the apps running now" },
      { area: "Visual effects", status: 'warn', detail: "Animations and shadows are on", penalty: 2, tip: "Matters most on weaker PCs (fix available)" },
      { area: "Windowed games", status: 'good', detail: "Optimizations for windowed games are on", penalty: 0 },
      // A policy requires Fast Startup here, so no turn-off fix is offered.
      { area: "Fast Startup", status: 'info', detail: "On, required by a policy on this PC", penalty: 0, state: { kind: 'on' }, source: "Required by a policy on this PC (Require use of fast startup)", tip: "A policy on this PC (Require use of fast startup) keeps Fast Startup on, so TweakHawk leaves it alone. Whoever manages this PC can change it. Restart always does a full, clean start." },
      // A policy decides update sharing here too, so no fix for it either.
      { area: "Delivery Optimization", status: 'info', detail: "Sharing updates with other PCs, set by a policy", penalty: 0, state: { kind: 'on' }, source: "Set by a policy on this PC (Delivery Optimization download mode)", tip: "A policy on this PC decides how Windows shares updates, so TweakHawk leaves it alone. Whoever manages this PC can change it." },
      // Sticky Keys is in use here, so its shortcut is left alone; the other two are already off.
      { area: "Accessibility shortcuts", status: 'info', detail: "No Accessibility shortcut can pop up mid-game", penalty: 0, state: { kind: 'off' }, source: "Read live from Windows (SystemParametersInfo)" },
      // A policy turns the older Copilot sidebar off, so no fix is offered.
      { area: "Copilot", status: 'info', detail: "The older Copilot sidebar is turned off by a policy", penalty: 0, state: { kind: 'off' }, source: "Set by a policy on this PC (Turn off Windows Copilot)", tip: "A policy on this PC decides this, so TweakHawk leaves it alone. The new Copilot app doesn't follow this setting. To remove it, go to Settings > Apps > Installed apps." },
    ],
    fixes: withPreview([
      { id: "refresh", title: "Set your screen to 144 Hz", why: "It runs at 60 Hz now, so you only see 60 frames a second however many your PC makes.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 10, selected: true },
      { id: "dvr", title: "Turn off Xbox Game Bar capture", why: "Stops background recording. Game Bar itself stays on, because AMD's X3D driver uses it to spot games.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: true },
      { id: "vfx", title: "Visual effects: best performance", why: "Turns off window animations, taskbar animations and shadows. Sign out and back in to see it.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
      { id: "x3d-driver", title: "Install AMD's chipset driver", why: "It includes the 3D V-Cache driver that steers games to the right cores on your Ryzen X3D chip.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 5, howTo: "Go to AMD's driver page yourself, pick Chipsets and your motherboard's socket and chipset (like AM5 X670), then install it and restart. TweakHawk never downloads or installs drivers.", selected: false },
      { id: "pcie-slot", title: "Check your graphics card's slot", why: "Your card can use 16 lanes but runs on 8.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 4, howTo: "Turn the PC off and unplug it. Check the card is in the top long slot, the one nearest the CPU, and pushed fully in. Your motherboard manual says if an M.2 drive or a second card shares that slot's lanes. TweakHawk can't change this.", selected: false },
      { id: "xmp", title: "Turn on XMP in BIOS", why: "Your RAM runs at its slow default speed. XMP (or EXPO on AMD) runs it at the speed on the box.", risk: 'risky', undoable: true, needsAdmin: true, infoOnly: true, gain: 6, howTo: "Restart, open BIOS (often the Del or F2 key), find XMP or EXPO, pick Profile 1, save and exit. If the PC won't start, clearing CMOS puts it back.", selected: false },
    ], true),
    kind: "Desktop PC", device: 'desktop', builtIn: false, twoGpus: false,
    // Same plan as the desktop sample: an NVIDIA card on a 144 Hz screen set to 60 Hz.
    presets: { ...samplePresets, gpu: "NVIDIA GeForce RTX 4070 SUPER" },
  },
  builtin: {
    label: 'Laptop with built-in graphics',
    cpu: 'Intel Core i5-1235U (12 threads)',
    gpu: 'Intel(R) Iris(R) Xe Graphics',
    ram: '8 GB DDR4 (1 stick)',
    checks: [
      { area: "Power plan", status: 'bad', detail: "Balanced is active, CPU may clock down mid-game", penalty: 15, tip: "Switch to High performance (fix available)" },
      { area: "Game Mode", status: 'good', detail: "On", penalty: 0 },
      { area: "Game Bar capture", status: 'warn', detail: "Capture is enabled", penalty: 4, tip: "Turn off Game Bar capture if you record with something else (fix available)" },
      { area: "GPU scheduling", status: 'good', detail: "Hardware-accelerated GPU scheduling is on", penalty: 0 },
      { area: "GPU driver", status: 'good', detail: "Intel(R) Iris(R) Xe Graphics, driver 32.0.15.6094 (83 days old)", penalty: 0 },
      { area: "RAM size", status: 'warn', detail: "8 GB installed", penalty: 4, tip: "Close browsers and launchers while gaming." },
      { area: "RAM speed", status: 'good', detail: "DDR4 at 3200 MT/s", penalty: 0 },
      { area: "RAM channels", status: 'warn', detail: "One stick = single channel", penalty: 10, tip: "Built-in graphics uses your RAM as video memory. If your laptop has a free slot, a second matching stick (dual channel) adds the most fps of any upgrade." },
      { area: "Refresh rate", status: 'good', detail: "60 Hz, the top rate Windows offers for it", penalty: 0 },
      { area: "PC type", status: 'info', detail: "Laptop with built-in graphics (Intel(R) Iris(R) Xe Graphics)", penalty: 0, tip: "Laptop advice is on: plug in to play, and the fixes focus on freeing up CPU and RAM" },
      { area: "Charger", status: 'good', detail: "Plugged in", penalty: 0 },
      { area: "Battery saver", status: 'warn', detail: "Battery saver is on", penalty: 8, tip: "It lowers CPU speed and pauses background work. Turn it off while you play (steps in Fixes)" },
      { area: "Connection", status: 'info', detail: "Online on Wi-Fi", penalty: 0, tip: "An Ethernet cable gives steadier ping. If lag spikes when someone streams or downloads, turn on SQM or QoS in your router" },
      { area: "Game overlays", status: 'good', detail: "None on", penalty: 0, source: "Read from Steam's settings file and the apps running now" },
      { area: "Visual effects", status: 'warn', detail: "Animations and shadows are on", penalty: 6, tip: "Switch to best performance (fix available)" },
      { area: "Windowed games", status: 'warn', detail: "Optimizations for windowed games are off", penalty: 2, tip: "Lowers input lag in borderless and windowed games (fix available)" },
      { area: "Transparency", status: 'warn', detail: "See-through taskbar and menus are on", penalty: 2, tip: "Turn off (fix available)" },
      { area: "Fast Startup", status: 'info', detail: "Off, because hibernation is off", penalty: 0, state: { kind: 'off' }, source: "Hibernation is off in Windows' settings, so Fast Startup can't run" },
      { area: "Delivery Optimization", status: 'info', detail: "Not sharing updates with other PCs", penalty: 0, state: { kind: 'off' }, source: "Read from Windows' settings" },
      // Windows wouldn't answer here, so it's Couldn't verify: no points, no fix.
      { area: "Accessibility shortcuts", status: 'unknown', detail: "Couldn't verify: Windows wouldn't say how its Accessibility shortcuts are set", penalty: 0, state: { kind: 'unknown', reason: "Couldn't verify: Windows wouldn't say how its Accessibility shortcuts are set" }, source: "Read from Windows' saved Accessibility settings" },
      { area: "Uptime", status: 'info', detail: "Running for 2 hours, 15 minutes, as Windows counts it", penalty: 0, source: "Read live from Windows' uptime counter" },
    ],
    fixes: withPreview([
      { id: "power", title: "Switch power plan to High performance", why: "Keeps your CPU at full speed instead of saving power. On a laptop this drains the battery faster.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 15, selected: true },
      { id: "dvr", title: "Turn off Xbox Game Bar capture", why: "Stops background recording. Win+Alt+R recording stops working until you undo.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: true },
      { id: "windowed", title: "Turn on optimizations for windowed games", why: "Borderless and windowed games get lower input lag, like fullscreen. Restart the game to see it.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
      { id: "vfx", title: "Visual effects: best performance", why: "Turns off window animations, taskbar animations and shadows. Sign out and back in to see it.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 6, selected: true },
      { id: "transparency", title: "Turn off transparency effects", why: "Makes the taskbar and menus solid. Saves a little GPU work.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 2, selected: true },
      { id: "battery-saver", title: "Turn off battery saver while you play", why: "It lowers CPU speed and pauses background work.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 8, howTo: "Click the battery icon on the taskbar and turn off Battery saver (Energy saver on Windows 11). Or open Settings > System > Power & battery.", selected: false },
      { id: "laptop-cool", title: "Keep your laptop cool and plugged in", why: "Laptops slow themselves down when they get hot, and most of all with built-in graphics.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 0, howTo: "Play on a hard, flat surface (not a bed or lap) so the vents can breathe, and keep the charger in. If your laptop has its own app with a power mode, pick Performance.", selected: false },
      { id: "built-in-games", title: "Game settings for built-in graphics", why: "With no graphics card, the biggest fps gains come from the game's own settings.", risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 0, howTo: "In each game: set the resolution to 1280x720 or turn on FSR or XeSS upscaling, pick the Low preset, and turn off shadows and anti-aliasing first. Close the browser and launchers while you play. The full list is on the Graphics mode screen.", selected: false },
    ]),
    kind: "Laptop", device: 'laptop', builtIn: true, twoGpus: false,
    presets: {
      gpu: "Intel(R) Iris(R) Xe Graphics", vendor: 'intel', features: [], refreshHz: 60, maxRefreshHz: 60, canApply: false, builtIn: true, cannotApply: "Intel's built-in graphics has no driver settings that add fps, so TweakHawk doesn't change any. Most of the fps comes from the game settings below and the fixes on the Fixes screen.", recommended: "maxfps", reason: "Built-in graphics shares power and memory with the CPU, so every frame counts more than extra sharpness.",
      presets: [
        { id: "maxfps", name: "Most fps", summary: "Lowest latency and the most frames. For shooters and slower PCs. Some tearing is possible.",
          auto: [],
          inGame: [
          { label: "Resolution", value: "1280x720, or your screen's resolution with XeSS or FSR on Performance", why: "Fewer pixels is the biggest fps gain on built-in graphics. Upscaling keeps text sharp.", source: "Intel graphics gaming support" },
          { label: "Graphics preset", value: "Low", why: "Then turn off shadows and anti-aliasing first, they cost the most.", source: "Intel graphics gaming support" },
          { label: "Frame cap", value: "30 or 60 fps, whichever it holds without dips", why: "A cap the PC always holds feels smoother than a higher number that keeps dropping, and keeps it cooler.", source: "Blur Busters G-SYNC 101" },
          { label: "Other apps", value: "Close the browser and game launchers", why: "Built-in graphics shares RAM with every open app.", source: "Intel graphics gaming support" },
          { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
          { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
        { id: "balanced", name: "Balanced", summary: "Low latency with a frame cap just under your refresh rate. Smooth, cooler and quieter.",
          auto: [],
          inGame: [
          { label: "Resolution", value: "1600x900, or your screen's resolution with XeSS or FSR on Balanced", why: "Fewer pixels is the biggest fps gain on built-in graphics. Upscaling keeps text sharp.", source: "Intel graphics gaming support" },
          { label: "Graphics preset", value: "Low, with textures on Medium if you have 16 GB of RAM", why: "Then turn off shadows and anti-aliasing first, they cost the most.", source: "Intel graphics gaming support" },
          { label: "Frame cap", value: "A steady 40 to 60 fps", why: "A cap the PC always holds feels smoother than a higher number that keeps dropping, and keeps it cooler.", source: "Blur Busters G-SYNC 101" },
          { label: "Other apps", value: "Close the browser and game launchers", why: "Built-in graphics shares RAM with every open app.", source: "Intel graphics gaming support" },
          { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
          { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
        { id: "quality", name: "Best looks", summary: "Sharper textures and no tearing. For single-player games. A little more latency.",
          auto: [],
          inGame: [
          { label: "Resolution", value: "Your screen's resolution with XeSS or FSR on Quality", why: "Fewer pixels is the biggest fps gain on built-in graphics. Upscaling keeps text sharp.", source: "Intel graphics gaming support" },
          { label: "Graphics preset", value: "Medium", why: "Then turn off shadows and anti-aliasing first, they cost the most.", source: "Intel graphics gaming support" },
          { label: "Frame cap", value: "30 fps, so it never drops", why: "A cap the PC always holds feels smoother than a higher number that keeps dropping, and keeps it cooler.", source: "Blur Busters G-SYNC 101" },
          { label: "Other apps", value: "Close the browser and game launchers", why: "Built-in graphics shares RAM with every open app.", source: "Intel graphics gaming support" },
          { label: "In-game V-Sync", value: "On", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
          { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" }] },
      ],
    },
  },
};
