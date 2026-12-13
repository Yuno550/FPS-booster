// Sample Look page for the browser preview, written the way the Rust side
// (core/src/look.rs) would describe a Windows 11 PC with nothing changed.
// The preview's buttons change only this sample.
import type { LookCard, LookReport } from './types.js';

export const LOOK_IDS = ['look-dark', 'look-taskbar-left', 'look-accent-taskbar', 'look-search-hide', 'look-taskview-hide', 'look-extensions'];

const PLACE: Record<string, { setting: string; place: string; now: string; new: string }[]> = {
  'look-dark': [
    { setting: 'Windows mode (Start, taskbar, Settings)', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\\SystemUsesLightTheme', now: '1', new: '0' },
    { setting: 'App mode', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\\AppsUseLightTheme', now: '1', new: '0' },
  ],
  'look-taskbar-left': [{ setting: 'Taskbar alignment (0 = left)', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarAl', now: '1', new: '0' }],
  'look-accent-taskbar': [{ setting: 'Accent colour on Start and the taskbar', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\\ColorPrevalence', now: '0', new: '1' }],
  'look-search-hide': [{ setting: 'Search on the taskbar (0 = hidden)', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Search\\SearchboxTaskbarMode', now: '1', new: '0' }],
  'look-taskview-hide': [{ setting: 'Task view button (0 = hidden)', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\ShowTaskViewButton', now: '1', new: '0' }],
  'look-extensions': [{ setting: 'Hide file extensions (0 = show them)', place: 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\HideFileExt', now: '1', new: '0' }],
};

export function sampleLookCard(id: string, on: boolean): LookCard {
  return {
    id,
    state: on ? 'on' : 'off',
    detail: on ? 'Set.' : "Windows' own look.",
    ours: on,
    changes: (PLACE[id] ?? []).map((c) => (on ? { ...c, now: c.new } : c)),
  };
}

export function sampleLook(): LookReport {
  return { cards: LOOK_IDS.map((id) => sampleLookCard(id, false)) };
}
