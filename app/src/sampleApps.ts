// Sample Background apps tab for the browser preview, written the way the
// Rust side (core/src/bgapps.rs) would describe a typical gaming PC: Chrome
// and Edge installed with nothing set, Discord closed, Wallpaper Engine
// running. The preview's buttons change only this sample.
import type { BgAppsReport, BgCard, CostRow } from './types.js';

/** The words core/src/bgapps.rs shows for each card and state. Only the
 *  ones the preview can reach. */
const DETAIL: Record<string, Partial<Record<BgCard['state'], string>>> = {
  'chrome-memsaver': {
    default: "Chrome's own setting (Settings > Performance).",
    on: 'On, balanced: idle tabs go to sleep.',
    max: 'On, maximum: idle tabs go to sleep soonest.',
  },
  'chrome-hwaccel': {
    default: "Chrome's own setting (on unless you changed it).",
    off: 'Off: Chrome draws pages and video on the CPU. Takes effect after Chrome restarts.',
  },
  'edge-sleeping-tabs': {
    default: "Edge's own setting (on, tabs sleep after 2 hours unless you changed it).",
    on: 'On: idle tabs sleep after 5 minutes.',
  },
  'edge-hwaccel': {
    default: "Edge's own setting (on unless you changed it).",
    off: 'Off: Edge draws pages and video on the CPU. Takes effect after Edge restarts.',
  },
  'discord-hwaccel': {
    on: "On (Discord's default).",
    off: 'Off: Discord draws on the CPU.',
  },
};

export function sampleCard(id: string, state: BgCard['state']): BgCard {
  return { id, state, detail: DETAIL[id]?.[state] ?? '', ours: state !== 'default' && !(id === 'discord-hwaccel' && state === 'on') };
}

export function sampleApps(): BgAppsReport {
  return {
    admin: true,
    cards: [
      sampleCard('chrome-memsaver', 'default'),
      sampleCard('chrome-hwaccel', 'default'),
      sampleCard('edge-sleeping-tabs', 'default'),
      sampleCard('edge-hwaccel', 'default'),
      sampleCard('discord-hwaccel', 'on'),
    ],
    discord: [{ folder: 'discord', name: 'Discord', running: false, hwAccel: null, ours: false, problem: null }],
    wallpaper: { running: true, stoppedByUs: false },
  };
}

const GB = 1024 ** 3;
const MB = 1024 ** 2;

/** The cost meter's sample, a little different each time so it looks live. */
export function sampleCost(tick = 0): CostRow[] {
  const wobble = (base: number, by: number, i: number) => Math.max(0, Math.round((base + Math.sin(tick / 2 + i) * by) * 10) / 10);
  return [
    { family: 'Chrome', count: 23, ram: 2.1 * GB, cpu: wobble(3.2, 1.5, 0), gpu: wobble(6, 3, 1) },
    { family: 'Discord', count: 6, ram: 610 * MB, cpu: wobble(1.1, 0.6, 2), gpu: wobble(2.5, 1.5, 3) },
    { family: 'Steam (web pages)', count: 7, ram: 480 * MB, cpu: wobble(0.6, 0.4, 4), gpu: wobble(0.8, 0.5, 5) },
    { family: 'Wallpaper Engine', count: 2, ram: 290 * MB, cpu: wobble(1.8, 0.8, 6), gpu: wobble(9, 4, 7) },
    { family: 'Spotify', count: 5, ram: 350 * MB, cpu: wobble(0.4, 0.3, 8), gpu: wobble(0.3, 0.2, 9) },
  ];
}
