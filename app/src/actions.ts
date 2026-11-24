// Everything a click can do. main.ts finds the button's data-action and
// calls the function with the same name here.
import { sampleChecks, scoreFrom } from './mock.js';
import { saveSettings, saveWelcomed, update } from './store.js';
import type { Route, Settings } from './types.js';

const routes: Route[] = ['home', 'fixes', 'results', 'settings'];
let scanTimer: number | undefined;
let benchTimer: number | undefined;

export const actions: Record<string, (arg: string) => void> = {
  go(arg) {
    // Only accept routes we know, so a bad value can't break the page.
    if (routes.includes(arg as Route)) update((s) => { s.route = arg as Route; });
  },

  /** Closes the first-run welcome. "scan" also starts the first check. */
  dismissWelcome(arg) {
    update((s) => { s.welcome = false; s.route = 'home'; });
    saveWelcomed();
    if (arg === 'scan') actions.startScan('');
  },

  toggleGameMode() {
    // Later: call the Rust side here, which runs the real power plan and app pausing.
    update((s) => { s.gameMode = !s.gameMode; });
  },

  startScan() {
    // Later this becomes: const checks = await invoke('run_scan').
    // For now we "find" one sample check every 300 ms so you can see the animation.
    window.clearInterval(scanTimer);
    update((s) => { s.scan = { phase: 'running', found: [] }; });
    scanTimer = window.setInterval(() => {
      update((s) => {
        s.scan.found.push(sampleChecks[s.scan.found.length]);
        if (s.scan.found.length >= sampleChecks.length) {
          window.clearInterval(scanTimer);
          s.scan.phase = 'done';
          const score = scoreFrom(s.scan.found);
          const date = new Date().toISOString();
          s.lastScan = { date, score };
          s.history.push({ date, score, fixesApplied: 0, note: 'Scan from this session' });
        }
      });
    }, 300);
  },

  toggleFix(id) {
    update((s) => {
      const fix = s.fixes.find((f) => f.id === id);
      if (fix && !fix.infoOnly) fix.selected = !fix.selected;
    });
  },

  toggleAllChecks() {
    update((s) => { s.showAllChecks = !s.showAllChecks; });
  },

  pickGame(arg) {
    update((s) => {
      const i = Number(arg);
      if (Number.isInteger(i) && i >= 0 && i < s.games.length) s.bench.game = i;
    });
  },

  runBench() {
    // Later: real fps capture (for example with Intel's PresentMon tool).
    window.clearInterval(benchTimer);
    update((s) => { s.bench.phase = 'running'; s.bench.progress = 0; });
    benchTimer = window.setInterval(() => {
      update((s) => {
        s.bench.progress = Math.min(100, s.bench.progress + 5);
        if (s.bench.progress >= 100) {
          window.clearInterval(benchTimer);
          s.bench.phase = 'done';
        }
      });
    }, 250);
  },

  toggleSetting(key) {
    update((s) => {
      const k = key as keyof Settings;
      if (typeof s.settings[k] === 'boolean') (s.settings as unknown as Record<string, boolean>)[k] = !s.settings[k];
    });
    saveSettings();
  },

  setTempUnit(arg) {
    if (arg === 'C' || arg === 'F') {
      update((s) => { s.settings.tempUnit = arg; });
      saveSettings();
    }
  },
};
