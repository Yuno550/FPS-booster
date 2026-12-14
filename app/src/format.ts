// Turning numbers and dates into friendly text.
import { LOCALE, t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { AppState, Check, CheckStatus, Fix, GameModeCounts, Risk, Settings } from './types.js';

/** One plain sentence about the score, the way a person would say it. */
export function scoreLabel(score: number): string {
  if (score >= 90) return t('score.tuned');
  if (score >= 75) return t('score.good');
  if (score >= 55) return t('score.faster');
  return t('score.needsFixes');
}

/** The score's color: blue is good, orange is so-so, pink needs work. */
export function scoreTone(score: number): 'blue' | 'orange' | 'pink' {
  if (score >= 75) return 'blue';
  if (score >= 55) return 'orange';
  return 'pink';
}

export function temp(celsius: number, unit: Settings['tempUnit']): string {
  const value = unit === 'F' ? celsius * 9 / 5 + 32 : celsius;
  return `${Math.round(value)}°${unit}`;
}

export function percentChange(before: number, after: number): string {
  const pct = ((after - before) / before) * 100;
  return `${pct >= 0 ? '+' : ''}${Math.round(pct)}%`;
}

/** "just now", "12 min ago", "3 h ago", or a date like "Nov 20". */
export function timeAgo(iso: string, now = new Date()): string {
  const then = new Date(iso);
  const minutes = Math.round((now.getTime() - then.getTime()) / 60000);
  if (minutes < 1) return t('time.justNow');
  if (minutes < 60) return t('time.minutes', { n: minutes });
  const hours = Math.round(minutes / 60);
  if (hours < 24) return t('time.hours', { n: hours });
  return shortDate(iso);
}

export function shortDate(iso: string): string {
  return new Date(iso).toLocaleDateString(LOCALE, { month: 'short', day: 'numeric' });
}

export function dateTime(iso: string): string {
  return new Date(iso).toLocaleString(LOCALE, {
    month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit',
  });
}

const riskKeys: Record<Risk, TextKey> = { safe: 'risk.safe', moderate: 'risk.moderate', risky: 'risk.risky' };
const statusKeys: Record<CheckStatus, TextKey> = { good: 'status.good', warn: 'status.warn', bad: 'status.bad', info: 'status.info', unknown: 'status.unknown' };

/** True when the person chose to ignore this check. */
export function isIgnored(s: AppState, c: Check): boolean {
  return s.settings.ignoredChecks.includes(c.area);
}

/** Which check each fix belongs to, so ignoring a check hides its fix too.
 *  The same areas the rules take each fix's points from. */
//  These are the check names the Rust side sends, in English, so they are
//  match keys and not shown text. They stay out of en.ts.
// What a problem means in game, by the check's name. The names come from
// the Rust side in English, so they are match keys. A check with no entry
// keeps its own name.
const PLAIN_TITLE: Record<string, TextKey> = {
  'Power plan': 'home.plain.power',
  'Refresh rate': 'home.plain.refresh',
  'Game Bar capture': 'home.plain.gameBar',
  'Game Mode': 'home.plain.gameMode',
  'Visual effects': 'home.plain.vfx',
  'Windowed games': 'home.plain.windowed',
  Transparency: 'home.plain.transparency',
  'Background apps': 'home.plain.bgApps',
  Mouse: 'home.plain.mouse',
  'USB power saving': 'home.plain.usb',
  'USB hub power saving': 'home.plain.usbHub',
  'Battery saver': 'home.plain.battery',
  'GPU scheduling': 'home.plain.hags',
  'GPU driver': 'home.plain.driver',
  'RAM speed': 'home.plain.ramSpeed',
  'Startup apps': 'home.plain.startup',
  Widgets: 'home.plain.widgets',
  'Tips and ads': 'home.plain.tips',
  'Game overlays': 'home.plain.overlays',
  'Game drives': 'home.plain.gameDrives',
  'Game drive space': 'home.plain.gameSpace',
  'Cable speed': 'home.plain.cable',
  'Wi-Fi signal': 'home.plain.wifiSignal',
  'Wi-Fi band': 'home.plain.wifiBand',
};

/** True for OneDrive, as Windows or the startup list names it. */
export function isOneDrive(name: string): boolean {
  return /onedrive/i.test(name);
}

/** The plain title for a problem, or nothing when the check keeps its own name. */
export function plainTitle(area: string): TextKey | undefined {
  return Object.prototype.hasOwnProperty.call(PLAIN_TITLE, area) ? PLAIN_TITLE[area] : undefined;
}

export const FIX_AREAS: Record<string, string> = {
  power: 'Power plan', gamemode: 'Game Mode', dvr: 'Game Bar capture', startup: 'Startup apps',
  vfx: 'Visual effects', transparency: 'Transparency', bgapps: 'Background apps', widgets: 'Widgets',
  tips: 'Tips and ads', hags: 'GPU scheduling', refresh: 'Refresh rate', windowed: 'Windowed games',
  temp: 'Temp files', 'shader-cache': 'Shader caches', mouse: 'Mouse', 'usb-suspend': 'USB power saving',
  'wifi-power': 'Wi-Fi power saving', 'usb-hub-power': 'USB hub power saving', 'screen-off-battery': 'Screen off on battery',
  'fast-startup': 'Fast Startup', 'delivery-opt': 'Delivery Optimization', 'access-hotkeys': 'Accessibility shortcuts',
  'copilot-off': 'Copilot', 'recall-off': 'Recall', 'windows-temp': 'Temp files', 'hibernate-off': 'Hibernation', 'ultimate-plan': 'Power plan',
  'store-bg-deny': 'Store apps in background', 'browser-bg': 'Browsers in background', 'restart-apps': 'Restart apps',
  // Cleanups with no row of their own go with the temp files row, like windows-temp.
  'crash-dumps': 'Temp files', 'launcher-cache': 'Temp files', 'recycle-bin': 'Temp files',
  'sched-tasks': 'Scheduled updaters',
  // Do it yourself.
  driver: 'GPU driver', rebar: 'Resizable BAR', xmp: 'RAM speed', 'screen-cable': 'Screen cable', charger: 'Charger',
  'battery-saver': 'Battery saver', 'pcie-slot': 'PCIe lanes', 'x3d-balanced': 'Power plan', 'x3d-driver': 'X3D driver',
  'laptop-gpu': 'PC type', 'laptop-mode': 'PC type', 'laptop-cool': 'PC type', 'built-in-games': 'PC type',
};

/** 840 MB, 2.4 GB: the same words as the Rust side's cleanup::size_words. */
export function sizeWords(bytes: number): string {
  const MB = 1_048_576;
  const GB = 1_073_741_824;
  if (bytes >= GB) {
    const gb = Math.round((bytes / GB) * 10) / 10;
    return `${Number.isInteger(gb) ? gb.toFixed(0) : gb.toFixed(1)} GB`;
  }
  return `${Math.max(1, Math.round(bytes / MB)).toLocaleString('en-US')} MB`;
}

/** The fixes to show and apply: none for a check the person ignored. */
export function shownFixes(s: AppState): Fix[] {
  const ignored = s.settings.ignoredChecks;
  if (ignored.length === 0) return s.fixes;
  return s.fixes.filter((f) => !ignored.includes(FIX_AREAS[f.id] ?? ''));
}

/** The score without the points of ignored checks, so ignoring a check the
 *  person doesn't care about stops it pulling the score down. Worked out
 *  again from the checks that still count, like the scan does (100 minus
 *  every penalty), because the scan's own score is already clamped at 0. */
export function shownScore(s: AppState): number {
  // During a check the rows aren't all in yet: keep the last finished score.
  if (s.scan.phase === 'running') return s.lastShown ?? s.lastScan.score;
  if (!s.scan.found.some((c) => isIgnored(s, c))) return s.lastScan.score;
  const lost = s.scan.found.filter((c) => !isIgnored(s, c)).reduce((sum, c) => sum + c.penalty, 0);
  return Math.max(0, Math.min(100, 100 - lost));
}

/** A fix's risk in words, like "Safe". */
export function riskText(risk: Risk): string {
  return t(riskKeys[risk]);
}

/** A check's result in words, like "Could be better". */
export function statusText(status: CheckStatus): string {
  return t(statusKeys[status]);
}

/** What the screen reader says after a Game mode switch: how many apps it
 *  calmed, or how many it put back. Empty when it changed none. */
export function gameModeNews(c: GameModeCounts | null): string {
  if (c && c.calmed > 0) return c.calmed === 1 ? t('live.calmedOne') : t('live.calmed', { n: c.calmed });
  if (c && c.restored > 0) return c.restored === 1 ? t('live.restoredOne') : t('live.restored', { n: c.restored });
  return '';
}

/** The Drift Guard fixes this check still offers. Only ones TweakHawk
 *  makes and can undo: never startup picks, cleaners or explain-only steps. */
export function restorableFixes(s: AppState): Fix[] {
  const ids = s.drift?.fixes ?? [];
  return s.fixes.filter((f) => ids.includes(f.id) && !f.infoOnly && f.undoable && f.id !== 'startup');
}

/** A date saved as seconds since 1970, for the screen. */
export function savedDate(secs: number): string {
  return shortDate(new Date(secs * 1000).toISOString());
}
