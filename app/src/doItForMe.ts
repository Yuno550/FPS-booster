// "Do it for me / Show me how / Skip" on the manual steps in Fixes.
//
// Most manual steps stay yours: drivers, BIOS, cables and laptop apps are
// never done by TweakHawk. Only steps on this short list get "Do it for me",
// and each one goes through a path that Undo or Put back already covers:
//   x3d-balanced  switches to Windows' Balanced plan (the Rust fix of the
//                 same id saves the old plan first; Undo all puts it back).
//   laptop-gpu    turns on "Use the graphics card" on your game profiles,
//                 so each game is set when it starts (Put back takes it off).
// "Show me how" shows the steps and, where Windows has one, a button that
// opens the right Settings page. "Skip" hides the step until Bring back.
import { t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { AppState, Fix } from './types.js';

/** The Settings pages TweakHawk may open, by name only. The addresses live
 *  in core/src/settings_link.rs (a test keeps the two lists the same). */
export const SETTINGS_PAGES = ['installedApps', 'powerSleep', 'batterySaver', 'graphics', 'storageSense', 'displayAdvanced'] as const;
export type SettingsPage = (typeof SETTINGS_PAGES)[number];
export const isSettingsPage = (x: string): x is SettingsPage => (SETTINGS_PAGES as readonly string[]).includes(x);

/** Each page's button label. */
export const PAGE_LABELS: Record<Exclude<SettingsPage, 'installedApps'>, TextKey> = {
  powerSleep: 'settingsLink.powerSleep',
  batterySaver: 'settingsLink.batterySaver',
  graphics: 'settingsLink.graphics',
  storageSense: 'settingsLink.storageSense',
  displayAdvanced: 'settingsLink.displayAdvanced',
};

/** The manual steps TweakHawk may do for you, and how. Nothing else. */
export const DO_IT_FOR_ME: Record<string, 'apply' | 'gameProfiles'> = {
  'x3d-balanced': 'apply',
  'laptop-gpu': 'gameProfiles',
};

/** What "Do it for me" does, said before you press it. */
const DO_IT_NOTES: Record<string, TextKey> = {
  'x3d-balanced': 'assist.does.balanced',
  'laptop-gpu': 'assist.does.gpu',
};

/** The Settings page a manual step's steps happen on, where there is one. */
export const STEP_PAGES: Record<string, Exclude<SettingsPage, 'installedApps'>> = {
  'battery-saver': 'batterySaver',
  'laptop-gpu': 'graphics',
  'power-mode': 'powerSleep',
  'vrr-check': 'displayAdvanced',
};

/** Whether "Do it for me" shows on this step. The graphics card choice
 *  only means something on a PC with two graphics chips. */
export function canDoItForMe(s: AppState, f: Fix): boolean {
  const how = DO_IT_FOR_ME[f.id];
  if (!f.infoOnly || !how) return false;
  return how === 'gameProfiles' ? s.twoGpus : true;
}

export function doItNote(id: string): string {
  const key = DO_IT_NOTES[id];
  return key ? t(key) : '';
}

/** Manual steps you skipped, still on the list from this check. */
export function skippedSteps(s: AppState, fixes: Fix[]): Fix[] {
  return fixes.filter((f) => f.infoOnly && s.settings.skippedSteps.includes(f.id));
}

/** Game profiles with no graphics card choice yet. One you turned off
 *  stays off: "Do it for me" only fills in the blanks. */
export function profilesWithoutCard(s: AppState): string[] {
  return s.settings.profiles.filter((p) => p.graphicsCard === undefined).map((p) => p.exe);
}
