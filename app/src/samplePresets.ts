// SAMPLE GPU presets for the preview page. Made by running the real Rust
// plan (core/src/gpu.rs) for an RTX 3060 on a 144 Hz screen set to 60 Hz,
// so the preview shows exactly what the app would show on that PC.
import type { PresetsInfo } from './types.js';

export const samplePresets: PresetsInfo = {
  gpu: 'NVIDIA GeForce RTX 3060 12 GB',
  vendor: 'nvidia',
  features: ['Reflex', 'DLSS'],
  refreshHz: 60,
  maxRefreshHz: 144,
  canApply: true,
  builtIn: false,
  cannotApply: '',
  recommended: 'balanced',
  reason: 'Low latency, with a cap just under your 144 Hz screen so it stays smooth and cooler.',
  presets: [
    { id: "maxfps", name: "Max FPS", summary: "Lowest latency and the most frames. For shooters and slower PCs. Some tearing is possible.",
      auto: [
        { label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
        { label: "Power management mode", value: "Prefer maximum performance", why: "Keeps GPU clocks up instead of dropping them between frames. Uses more power, even on the desktop.", source: "NVIDIA Control Panel help", key: "nv-power", place: "NVIDIA driver, global profile (setting 0x1057EB71)" },
        { label: "Low Latency Mode", value: "On", why: "Keeps at most one frame waiting for the GPU, which cuts lag when the GPU is busy. Games with Reflex replace this automatically.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
        { label: "Texture filtering quality", value: "High performance", why: "The fastest texture setting. The difference is small but free.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
        { label: "Vertical sync", value: "Off", why: "V-Sync makes frames wait for the screen. Off is fastest, but you may see tearing.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
        { label: "Max Frame Rate", value: "No cap", why: "Every frame the GPU can make. Turn on Reflex in the game to keep latency low.", source: "NVIDIA system latency guide", key: "nv-cap", place: "NVIDIA driver, global profile (setting 0x10835002)" },
        { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
      inGame: [
        { label: "NVIDIA Reflex", value: "On + Boost", why: "The biggest latency cut you can get. Boost also keeps clocks up when the CPU is the limit.", source: "NVIDIA system latency guide" },
        { label: "DLSS Super Resolution", value: "Performance", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
        { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
        { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
        { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
    { id: "balanced", name: "Balanced", summary: "Low latency with a frame cap just under your refresh rate. Smooth, cooler and quieter.",
      auto: [
        { label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
        { label: "Low Latency Mode", value: "On", why: "Keeps at most one frame waiting for the GPU, which cuts lag when the GPU is busy. Games with Reflex replace this automatically.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
        { label: "Texture filtering quality", value: "Quality", why: "NVIDIA's default, a good middle.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
        { label: "Vertical sync", value: "Use the 3D application setting", why: "Each game decides. The frame cap below stops most tearing on G-SYNC screens.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
        { label: "Max Frame Rate", value: "141 fps", why: "3 under your refresh rate, so G-SYNC never switches off and the GPU never piles up frames.", source: "Blur Busters G-SYNC 101", key: "nv-cap", place: "NVIDIA driver, global profile (setting 0x10835002)" },
        { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
      inGame: [
        { label: "NVIDIA Reflex", value: "On", why: "The biggest latency cut you can get, in every game that has it.", source: "NVIDIA system latency guide" },
        { label: "DLSS Super Resolution", value: "Balanced or Quality", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
        { label: "In-game V-Sync", value: "Off", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
        { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" },
        { label: "Mouse polling rate", value: "1000 Hz (in your mouse app)", why: "125 Hz adds up to about 3 ms of delay on average.", source: "NVIDIA system latency guide" }] },
    { id: "quality", name: "Best Quality", summary: "Sharper textures and no tearing. For single-player games. A little more latency.",
      auto: [
        { label: "Screen refresh rate", value: "144 Hz (now 60 Hz)", why: "Your screen can show more frames than Windows is sending it.", source: "NVIDIA system latency guide", place: "Windows display settings (\\\\.\\DISPLAY1)" },
        { label: "Low Latency Mode", value: "Off (the game decides)", why: "Left to the game, so Frame Generation and Reflex work as designed.", source: "NVIDIA system latency guide", key: "nv-latency", place: "NVIDIA driver, global profile (setting 0x007BA09E)" },
        { label: "Texture filtering quality", value: "High quality", why: "The sharpest textures, for a small fps cost.", source: "NVIDIA Control Panel help", key: "nv-texture", place: "NVIDIA driver, global profile (setting 0x00CE2691)" },
        { label: "Vertical sync", value: "On", why: "No tearing. With G-SYNC, driver V-Sync on and in-game V-Sync off is the setup Blur Busters measured as best.", source: "Blur Busters G-SYNC 101", key: "nv-vsync", place: "NVIDIA driver, global profile (setting 0x00A879CF)" },
        { label: "Preferred refresh rate", value: "Highest available", why: "Games run at your screen's top refresh rate, not 60 Hz.", source: "NVIDIA Control Panel help", key: "nv-refresh", place: "NVIDIA driver, global profile (setting 0x0064B541)" }],
      inGame: [
        { label: "NVIDIA Reflex", value: "On", why: "The biggest latency cut you can get, in every game that has it.", source: "NVIDIA system latency guide" },
        { label: "DLSS Super Resolution", value: "Quality, or DLAA if you have fps to spare", why: "Renders at a lower resolution and upscales it. Lower modes mean more fps.", source: "NVIDIA system latency guide" },
        { label: "In-game V-Sync", value: "Off (the driver does it now)", why: "Game V-Sync adds the most lag. Leave it off unless you see tearing you hate.", source: "Blur Busters G-SYNC 101" },
        { label: "Display mode", value: "Fullscreen (borderless is fine in DX12 games)", why: "Exclusive fullscreen has the lowest latency in older DX11 games.", source: "Blur Busters G-SYNC 101" }] },
  ],
};
