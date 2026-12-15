// Everything a click can do. main.ts finds the button's data-action and
// calls the function with the same name here.
//
// Most actions have two paths:
//   real   = inside the Windows app. Calls the Rust side through backend.ts.
//   sample = the browser preview. Plays pretend with sample data.
import { sampleDriverPanel } from './sampleDriver.js';
import { sampleUsb } from './sampleUsb.js';
import { sampleCard, sampleApps, sampleCost } from './sampleApps.js';
import { sampleLook, sampleLookCard, LOOK_IDS } from './sampleLook.js';
import { ASKS_TWICE, STEP_IDS } from './views/apps.js';
import { backend, connect, errorText } from './backend.js';
import { loadInstallers, loadSsd, loadStorageDrives, storageActions } from './storageActions.js';
import { crashActions, loadCrashes } from './crashActions.js';
import { initialState, SAMPLE_CALMED, sampleChanges, sampleChecks, sampleDrift, scoreFrom, withSources } from './mock.js';
import { samplePcs } from './samplePcs.js';
import { buildReport } from './report.js';
import { gameModeCounts, gameModeDoesSomething, gameModeOptions, gameModeSwitchedByHand, gpuChangedByHand, normalizeExe, refreshGpuChoices } from './profiles.js';
import { languages, t } from './i18n/index.js';
import { fixName, nameForRun, newRunId, pickedPair, presetName, proofFor } from './compare.js';
import { exportProfiles, mergeProfiles, readSharedProfiles } from './share.js';
import { isBusy } from './busy.js';
import { isStripCorner } from './stripText.js';
import { readCheck, sampleOffer } from './updates.js';
import { APP_VERSION } from './version.js';
import { restorableFixes, shownFixes, shownScore } from './format.js';
import { getState, saveAppsDone, saveFixResults, saveFpsRuns, saveHistory, saveSettings, saveWelcomed, update } from './store.js';
import { FIX_FILTERS, recordResults, tierOf, SETTLES_AT_ONCE, SHADER_RESET } from './fixResults.js';
import { GUIDE_STEPS, guideIndex } from './components/guide.js';
import { bannerAfterFixes, bannerAfterPreset, bannerCanUndo, keepOrRevertShows, readConfirmArg } from './applySafety.js';
import { canDoItForMe, DO_IT_FOR_ME, isSettingsPage, profilesWithoutCard } from './doItForMe.js';
import type { AppState, BgAppsResult, BgCard, Fix, FixFilter, Notice, Route, Settings, UndoReport } from './types.js';

const routes: Route[] = ['home', 'fixes', 'presets', 'look', 'ports', 'apps', 'storage', 'status', 'results', 'settings'];
let scanTimer: number | undefined;
/** A driver panel read asked for while one was running: it runs once that
 *  one ends, so a change made meanwhile never shows the older values. */
let driverReadAgain = false;
/** Counts health-line reads, so only the newest answer is shown. */
let gameHealthAsk = 0;

/** Reads "Start with Windows" from Windows again. Only reads. Real app only. */
export function refreshStartup(): void {
  if (!getState().real) return;
  backend
    .startWithWindowsStatus()
    .then((st) => update((s) => { s.startup = st; s.startupUnread = false; }))
    // Not read isn't Off: the switch says so and asks Windows again on a press.
    .catch(() => update((s) => { s.startupUnread = true; }));
}

/** Preview only: each sample driver setting as it was before you changed it. */
const sampleOriginals = new Map<string, { now?: string; nowText: string }>();

/** What the driver panel picks its suggestions from. */
function panelFacts(): { laptop: boolean; lowEnd: boolean } {
  const s = getState();
  return { laptop: /laptop/i.test(s.pc.kind), lowEnd: s.lowEnd };
}
let benchTimer: number | undefined;
/** The last fps test removed, with where it was, for the notice's Undo. */
let removedRun: { run: AppState['fpsRuns'][number]; at: number; a: boolean; b: boolean } | null = null;

/** The notice title after applying: what worked, and what didn't. */
export function fixTitle(applied: number, failed: number): string {
  if (applied === 0) return t('notice.noFixesWereApplied');
  if (failed === 0) return applied === 1 ? t('notice.fixesApplied1') : t('notice.fixesAppliedN', { n: applied });
  return t(applied === 1 ? 'notice.fixesPartly1' : 'notice.fixesPartlyN', { n: applied, failed });
}

/** The Recycle Bin size the person said yes to, only while it's the size
 *  the fix shows. Null otherwise: the bin is then never emptied. */
export function recycleConfirmed(s: AppState): number | null {
  const bin = s.fixes.find((f) => f.id === 'recycle-bin');
  return bin?.bytes && s.recycleOk === bin.bytes ? bin.bytes : null;
}

/** The shader cache reset, only while the person said yes to the size the
 *  fix shows. False otherwise: Apply then leaves the caches alone. */
export function shaderConfirmed(s: AppState): boolean {
  const c = s.fixes.find((f) => f.id === SHADER_RESET);
  return !!c?.bytes && s.shaderOk === c.bytes;
}

/** The shader cache size the person said yes to, for apply_fixes: only
 *  while the reset is ticked and confirmed for the size it shows. Null
 *  otherwise, and the Windows side then leaves the caches alone. */
function shaderConfirmedBytes(s: AppState): number | null {
  const c = s.fixes.find((f) => f.id === SHADER_RESET);
  return c?.selected && shaderConfirmed(s) ? c.bytes ?? null : null;
}

/** Fixes that should be gone after a fresh check but aren't. Startup apps
 * and temp files can come back on their own, so they're left out. */
export function stillNeeded(picked: Fix[], fresh: Fix[]): string[] {
  // HAGS is left out: it only reads as changed after a restart.
  return picked
    .filter((f) => SETTLES_AT_ONCE.has(f.id) && fresh.some((x) => x.id === f.id && !x.infoOnly))
    .map((f) => f.title);
}

/** A red notice: what didn't work, with the error under it. */
function errorNotice(title: string, e: unknown): Notice {
  return { tone: 'bad', title, lines: [errorText(e)] };
}

/** Undo or Revert put back only part: how many went back, and what's left. */
function undoLeftNotice(r: UndoReport, notes: string[]): Notice {
  return {
    tone: 'bad',
    title: (r.left.length === 1 ? t('notice.undoLeftTitle1') : t('notice.undoLeftTitle', { n: r.left.length })),
    lines: [(r.restored === 1 ? t('notice.undoLeft1') : t('notice.undoLeft', { n: r.restored })), ...r.left, ...notes],
  };
}

/** Revert found nothing of TweakHawk's left to put back. */
function revertNothingNotice(notes: string[]): Notice {
  return { tone: 'good', title: t('notice.revertNothing'), lines: notes.length ? notes : [t('notice.revertNothingLine')] };
}

/** The Windows restore point, when Settings asks for one, before any change.
 *  If it fails, nothing changes, so the person decides whether to go on
 *  without one. */
function restorePointFirst(wanted: boolean): Promise<string[]> {
  return wanted
    ? backend.restorePoint().then((note) => [note], (e) => Promise.reject(new Error(t('notice.noFixesBecause', { error: errorText(e) }))))
    : Promise.resolve([]);
}

/** Runs what "Back up & apply" was for. */
function runConfirmed(kind: 'fixes' | 'preset' | 'restore', arg: string): void {
  if (kind === 'fixes') actions.applyFixes('');
  else if (kind === 'preset') actions.applyPreset(arg);
  else actions.restoreSetup('');
}

/** The banner once the GPU preset is back: gone, unless fixes are left to undo. */
function withoutPreset(b: AppState['applyBanner']): AppState['applyBanner'] {
  return b && b.fixes.length > 0 ? { ...b, preset: false } : null;
}

/**
 * Real scan. `note` and `fixesApplied` go into the score history.
 * Returns the new score, or null if the check failed.
 *
 * `keepNotice`: the check runs after a change, so a failed check adds a line
 * to the change's notice instead of hiding what the change did. Only to that
 * notice: if another one (an fps test) replaced it meanwhile, the failure
 * gets its own.
 */
async function realScan(note: string, fixesApplied = 0, keepNotice = false): Promise<number | null> {
  if (getState().scan.phase === 'running') return null;
  const previous = getState().scan;
  const changeNotice = keepNotice ? getState().notice : null;
  update((s) => { s.lastShown = shownScore(s); s.scan = { phase: 'running', found: [] }; });
  try {
    const report = await backend.scan();
    const date = new Date().toISOString();
    update((s) => {
      const prevSelected = keepNotice ? new Map(s.fixes.map((f) => [f.id, f.selected])) : null;
      // What the person had ticked under each fix (startup apps, scheduled tasks).
      const prevChildren = keepNotice
        ? new Map(s.fixes.map((f) => [f.id, new Map([...(f.apps ?? []), ...(f.tasks ?? [])].map((c) => [c.id, c.selected]))]))
        : null;
      s.scan = { phase: 'done', found: report.checks };
      s.fixes = prevSelected && prevChildren
        ? report.fixes.map((f) => {
            const known = prevChildren.get(f.id);
            // A child the person never saw is never ticked for them, and a fix
            // that has one is unticked, so it can't be applied unreviewed.
            let unseen = false;
            const keep = <T extends { id: string; selected: boolean }>(list: T[] | undefined): T[] | undefined =>
              list?.map((c) => {
                const was = known?.get(c.id);
                if (was === undefined) { unseen = true; return { ...c, selected: false }; }
                return { ...c, selected: was };
              });
            const apps = keep(f.apps);
            const tasks = keep(f.tasks);
            const fixed: Fix = { ...f, ...(apps ? { apps } : {}), ...(tasks ? { tasks } : {}) };
            fixed.selected = f.id === 'recycle-bin' || f.id === SHADER_RESET || unseen ? false : (prevSelected.get(f.id) ?? false);
            return fixed;
          })
        : report.fixes;
      // A new fix list starts with both cleanups unticked, so their second
      // boxes start unticked too.
      s.recycleOk = undefined;
      s.shaderOk = undefined;
      s.pc = report.pc;
      s.isAdmin = report.isAdmin;
      s.presets = report.presets;
      s.twoGpus = report.twoGpus;
      s.noise = report.noise ?? null;
      s.lowEnd = report.looksLowEnd;
      if (!report.presets.presets.some((p) => p.id === s.openPreset)) s.openPreset = '';
      s.lastScan = { date, score: report.score };
      // The score the ring shows (ignored checks left out), so the newest
      // point on Results matches Home.
      s.history.push({ date, score: shownScore(s), fixesApplied, note });
      s.knownGood = report.knownGood ?? null;
      s.drift = report.drift ?? null;
      if (!s.drift) s.driftOpen = false;
      // A report box from before this check would show old results.
      s.reportText = '';
    });
    saveHistory();
    // The score the ring shows: ignored checks left out.
    return shownScore(getState());
  } catch (e) {
    // Put the last results back, so a failed check doesn't look like "all clear".
    update((s) => {
      s.scan = previous.phase === 'running' ? { phase: 'idle', found: [] } : previous;
      if (changeNotice && s.notice === changeNotice) s.notice.lines.push(t('notice.checkAfterFailed', { error: errorText(e) }));
      else s.notice = errorNotice(t('notice.theCheckDidntFinish'), e);
    });
    return null;
  } finally {
    // Every change runs a check afterwards, and the driver panel's suggestions
    // come from the check (laptop, low-end PC, which card). So read the panel
    // again here when it's showing or was read before. History too: every
    // change writes a line to it.
    reloadDriverIfShown();
    reloadChangesIfLoaded();
    reloadUsbIfLoaded();
    reloadAppsIfLoaded();
  }
}

/** Undo everything puts Chrome's, Edge's and Discord's settings back too, so
 *  the Background apps tab reads again: now on that screen, else next visit. */
let appsStale = false;
function reloadAppsIfLoaded(): void {
  const st = getState();
  // The preview's sample doesn't change on a check. And no redraw here when
  // the tab isn't showing: a redraw right as a check ends would cut short
  // its rows coming in one after another.
  if (!st.real || st.apps.phase !== 'done') return;
  if (st.route === 'apps') actions.loadApps('');
  else appsStale = true;
}

/** The cost meter's timer: every 2 seconds while the tab shows. */
let costTimer: number | undefined;
let costTick = 0;
let costInFlight = false;
const COST_EVERY_MS = 2000;

/** Reads the cost meter once. Only reads. */
function readCost(): void {
  const s0 = getState();
  if (!s0.real) {
    costTick += 1;
    update((s) => { s.apps.cost = sampleCost(costTick); });
    return;
  }
  if (costInFlight) return;
  costInFlight = true;
  backend
    .bgAppsCost()
    .then((rows) => update((s) => { s.apps.cost = rows; }))
    .catch(() => { /* keep the last numbers */ })
    .finally(() => { costInFlight = false; });
}

/** Starts the meter, and stops it once the tab closes or the window hides. */
function watchCost(): void {
  if (costTimer !== undefined) return;
  readCost();
  costTimer = window.setInterval(() => {
    if (getState().route !== 'apps') {
      window.clearInterval(costTimer);
      costTimer = undefined;
      return;
    }
    if (typeof document !== 'undefined' && document.hidden) return;
    readCost();
  }, COST_EVERY_MS);
}

/** The sample tab after a change or Undo, the way the app would show it. */
function sampleAfter(card: string, choice: string | null): BgAppsResult {
  const r = getState().apps.report ?? sampleApps();
  const undo = choice === null;
  const back: BgCard['state'] = card === 'discord-hwaccel' ? 'on' : 'default';
  const state: BgCard['state'] = undo ? back : (choice as BgCard['state']);
  const cards = r.cards.map((c) => (c.id === card ? sampleCard(card, state) : c));
  return { changed: true, note: undo ? t('apps.sample.undone') : t('apps.sample.done'), report: { ...r, cards } };
}

function runAppsChange(card: string, choice: string | null): void {
  const s0 = getState();
  if (isBusy(s0) || s0.apps.busy) return;
  const tag = `${card}:${choice ?? 'undo'}`;
  if (!s0.real) {
    const r = sampleAfter(card, choice);
    update((s) => { s.apps.report = r.report; s.apps.note = { card, text: r.note, tone: 'good' }; s.apps.confirm = null; });
    return;
  }
  update((s) => { s.apps.busy = tag; s.apps.confirm = null; s.apps.note = null; });
  const call = choice === null ? backend.bgAppsUndo(card) : backend.bgAppsSet(card, choice);
  call
    .then((r) => update((s) => {
      s.apps.report = r.report;
      s.apps.phase = 'done';
      s.apps.note = { card, text: r.note, tone: 'good' };
    }))
    .catch((e) => update((s) => { s.apps.note = { card, text: errorText(e), tone: 'bad' }; }))
    .finally(() => {
      update((s) => { s.apps.busy = null; });
      // History has a new line now.
      reloadChangesIfLoaded();
    });
}

function runLookChange(card: string, undo: boolean): void {
  const s0 = getState();
  if (isBusy(s0) || s0.look.busy || !LOOK_IDS.includes(card)) return;
  if (!s0.real) {
    const cards = (s0.look.report ?? sampleLook()).cards.map((c) => (c.id === card ? sampleLookCard(card, !undo) : c));
    update((s) => {
      s.look.report = { cards };
      s.look.note = { card, text: undo ? t('apps.sample.undone') : t('apps.sample.done'), tone: 'good' };
    });
    return;
  }
  update((s) => { s.look.busy = `${card}:${undo ? 'undo' : 'set'}`; s.look.note = null; });
  (undo ? backend.lookUndo(card) : backend.lookSet(card))
    .then((r) => update((s) => {
      s.look.report = r.report;
      s.look.phase = 'done';
      s.look.note = { card, text: r.note, tone: 'good' };
    }))
    .catch((e) => update((s) => { s.look.note = { card, text: errorText(e), tone: 'bad' }; }))
    .finally(() => {
      update((s) => { s.look.busy = null; });
      // Read again, so a change that only half went through still shows Undo.
      actions.loadLook('');
      // History has a new line now.
      reloadChangesIfLoaded();
    });
}

/** A change (USB hub power saving, or Undo) can change what USB ports
 *  shows. On that screen it reads again now, elsewhere on the next visit.
 *  Only reads. */
function reloadUsbIfLoaded(): void {
  const st = getState();
  if (st.usb.phase !== 'done') return;
  if (st.route === 'ports') actions.checkPorts('');
  else update((s) => { s.usb.phase = 'idle'; });
}

/** Reads the driver panel again when it's showing or was read before, so
 *  it never shows values from before a change. Only reads. */
export function reloadDriverIfShown(): void {
  const st = getState();
  if (st.driver.phase !== 'idle' || st.route === 'presets') actions.loadDriver('');
}

/** Reads Settings > History again once it has been opened, so a change made
 *  anywhere shows there. Only reads. */
function reloadChangesIfLoaded(): void {
  if (getState().changes !== null) actions.loadChanges('');
}

/** The checks of the sample PC on show in the preview. */
function sampleChecksNow(): typeof sampleChecks {
  const pc = samplePcs[getState().samplePc];
  return pc ? withSources(pc.checks) : sampleChecks;
}

function sampleScan(): void {
  // Sample: we "find" one check every 300 ms so you can see the animation.
  window.clearInterval(scanTimer);
  const checks = sampleChecksNow();
  update((s) => { s.lastShown = shownScore(s); s.scan = { phase: 'running', found: [] }; });
  scanTimer = window.setInterval(() => {
    update((s) => {
      s.scan.found.push({ ...checks[s.scan.found.length] });
      if (s.scan.found.length >= checks.length) {
        window.clearInterval(scanTimer);
        s.scan.phase = 'done';
        const score = scoreFrom(s.scan.found);
        const date = new Date().toISOString();
        s.lastScan = { date, score };
        s.history.push({ date, score: shownScore(s), fixesApplied: 0, note: t('notice.scanFromThisSession') });
        s.reportText = '';
        // Preview only: once a copy is saved, the next check shows how the
        // Drift Banner looks when Windows turns a setting back.
        s.drift = s.knownGood ? sampleDrift(s.knownGood.savedAt) : null;
        if (!s.drift) s.driftOpen = false;
      }
    });
  }, 300);
}

/** Flips one on/off choice on a saved game profile. */
function flipProfile(exe: string, key: 'graphicsCard' | 'fullscreenOff' | 'dpiOverride' | 'gameMode'): void {
  update((s) => {
    const p = s.settings.profiles.find((x) => x.exe === exe);
    if (p) p[key] = !p[key];
  });
  saveSettings();
}

/** Counts game strip calls, so only the newest one's failure rolls back. */
let stripCalls = 0;

export const actions: Record<string, (arg: string) => void> = {
  ...storageActions,
  ...crashActions,
  /** The Menu button in the slim top bar. */
  toggleNav() {
    update((s) => { s.navOpen = !s.navOpen; });
  },

  /** "See fix": open Fixes on the card for one check, clear of any search
   *  or filter that would hide it, and move focus to it. */
  seeFix(arg) {
    const fix = getState().fixes.find((f) => f.id === arg);
    if (!fix) return;
    actions.go('fixes');
    update((s) => {
      s.fixQuery = '';
      s.fixFilter = 'all';
      if (tierOf(fix) === 'advanced') s.advancedOpen = true;
    });
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const row = document.querySelector<HTMLElement>(`[data-fixrow="${arg}"]`);
      if (!row) return;
      row.scrollIntoView({ block: 'center' });
      row.querySelector<HTMLElement>('[data-key]')?.focus({ preventScroll: true });
      row.classList.add('fix-flash');
    }));
  },

  go(arg) {
    // Only accept routes we know, so a bad value can't break the page.
    if (!routes.includes(arg as Route)) return;
    update((s) => {
      s.navOpen = false;
      s.route = arg as Route;
      // History and This PC have their own sidebar tabs. Pressing Settings
      // after one of them should open Settings itself, not stay on that tab.
      if (arg === 'settings' && (s.settingsArea === 'history' || s.settingsArea === 'pc')) s.settingsArea = 'general';
    });
    // The USB screen looks the first time it opens. Looking only reads.
    if (arg === 'ports' && getState().usb.phase === 'idle') actions.checkPorts('');
    // The Look page reads when it opens. Only reads.
    if (arg === 'look') actions.loadLook('');
    // The Background apps tab reads when it opens, and its meter runs while it shows. Only reads.
    if (arg === 'apps') {
      if (getState().apps.phase === 'idle' || appsStale) actions.loadApps('');
      watchCost();
    }
    // Storage Map reads the drives (and SSD health, for the badges) each
    // visit, System Status reads SSD health once, and Fixes looks for old
    // installers in Downloads. All only read.
    if (arg === 'storage') loadStorageDrives();
    if ((arg === 'storage' || arg === 'status') && getState().status.ssd === null) loadSsd();
    if (arg === 'status' && getState().status.crashes === null) loadCrashes();
    if (arg === 'fixes' && getState().sweep.phase === 'idle') loadInstallers();
    // So does the driver panel on the Presets screen. Also only reads.
    if (arg === 'presets' && getState().driver.phase === 'idle') actions.loadDriver('');
    // And each saved game's health line, every visit. Only reads.
    if (arg === 'presets') actions.loadGameHealth('');
  },

  /** Reads each NVIDIA or AMD driver setting as it is now. Only reads. */
  loadDriver() {
    const s0 = getState();
    if (s0.driver.phase === 'running') {
      driverReadAgain = true;
      return;
    }
    if (!s0.real) {
      sampleOriginals.clear();
      update((s) => {
        s.driver = { phase: 'done', panel: sampleDriverPanel(s.presets?.vendor ?? '', s.presets?.maxRefreshHz ?? 0), error: '', busyKey: '' };
      });
      return;
    }
    // The driver can only be read once a check has found an NVIDIA or AMD card.
    if (!s0.presets?.canApply) return;
    update((s) => { s.driver.phase = 'running'; s.driver.error = ''; });
    driverReadAgain = false;
    const f = panelFacts();
    backend
      .driverPanel(f.laptop, f.lowEnd)
      .then((panel) => update((s) => { s.driver = { phase: 'done', panel, error: '', busyKey: s.driver.busyKey }; }))
      .catch((e) => update((s) => { s.driver = { phase: 'done', panel: s.driver.panel, error: errorText(e), busyKey: s.driver.busyKey }; }))
      .finally(() => {
        if (driverReadAgain) actions.loadDriver('');
      });
  },

  /** Changes one driver setting ("nv-power:max"). The old value is saved first (Rust side). */
  setDriver(arg) {
    const [key = '', choice = ''] = arg.split(':');
    const s0 = getState();
    const row = s0.driver.panel?.rows.find((r) => r.key === key);
    const pick = row?.choices.find((c) => c.id === choice);
    if (!row || !pick || !row.supported || row.now === choice || isBusy(s0)) return;
    if (!s0.real) {
      update((s) => {
        const r = s.driver.panel?.rows.find((x) => x.key === key);
        if (!r) return;
        if (!sampleOriginals.has(key)) sampleOriginals.set(key, { now: r.now, nowText: r.nowText });
        r.now = choice;
        r.nowText = pick.label;
        r.changed = true;
        if (r.presetManaged && s.presets) delete s.presets.applied;
        s.notice = { tone: 'good', title: t('notice.driverSetPreview', { name: row.label, value: pick.label }), lines: [t('notice.inTheAppThis')] };
      });
      return;
    }
    update((s) => { s.busy = 'driver'; s.driver.busyKey = key; s.notice = null; });
    const f = panelFacts();
    backend
      .driverSet(key, choice, f.laptop, f.lowEnd)
      .then((r) => {
        const ok = r.problems.length === 0 && r.applied.length > 0;
        update((s) => {
          s.busy = null;
          s.driver.busyKey = '';
          s.notice = { tone: ok ? 'good' : 'bad', title: ok ? `${row.label}: ${pick.label}` : t('notice.driverDidntChange', { name: row.label }), lines: [...r.problems, ...r.notes] };
          if (ok && row.presetManaged && s.presets) delete s.presets.applied;
          // A hand change is undone with its own Put back, not Undo preset,
          // so it doesn't show the Undo preset button.
        });
        if (r.applied.length > 0 && row.presetManaged) gpuChangedByHand();
        actions.loadDriver('');
        reloadChangesIfLoaded();
      })
      .catch((e) => {
        update((s) => {
          s.busy = null;
          s.driver.busyKey = '';
          // The error can come after the driver took the value (saving the
          // backup), so don't claim nothing changed: the panel read below shows it.
          s.notice = { tone: 'bad', title: t('notice.driverMayNotHaveChanged', { name: row.label }), lines: [errorText(e), t('notice.theValuesBelowAre')] };
        });
        actions.loadDriver('');
        reloadChangesIfLoaded();
      });
  },

  /** Puts one driver setting back to how it was before TweakHawk changed it. */
  putBackDriver(key) {
    const s0 = getState();
    const row = s0.driver.panel?.rows.find((r) => r.key === key);
    if (!row || !row.changed || isBusy(s0)) return;
    if (!s0.real) {
      update((s) => {
        const r = s.driver.panel?.rows.find((x) => x.key === key);
        const old = sampleOriginals.get(key);
        if (!r || !old) return;
        r.now = old.now;
        r.nowText = old.nowText;
        r.changed = false;
        sampleOriginals.delete(key);
        if (r.presetManaged && s.presets) delete s.presets.applied;
        s.notice = { tone: 'good', title: t('notice.driverBackPreview', { name: row.label }), lines: [] };
      });
      return;
    }
    update((s) => { s.busy = 'driver'; s.driver.busyKey = key; s.notice = null; });
    const f = panelFacts();
    backend
      .driverPutBack(key, f.laptop, f.lowEnd)
      .then((r) => {
        const ok = r.problems.length === 0;
        update((s) => {
          s.busy = null;
          s.driver.busyKey = '';
          s.notice = { tone: ok ? 'good' : 'bad', title: t(ok ? 'notice.driverBack' : 'notice.driverNotBack', { name: row.label }), lines: [...r.problems, ...r.notes] };
          // Part of a preset went back by hand, so the Rust side unmarked it too.
          if (r.applied.length > 0 && row.presetManaged && s.presets) delete s.presets.applied;
        });
        if (r.applied.length > 0 && row.presetManaged) gpuChangedByHand();
        actions.loadDriver('');
        reloadChangesIfLoaded();
      })
      .catch((e) => {
        update((s) => {
          s.busy = null;
          s.driver.busyKey = '';
          s.notice = { tone: 'bad', title: t('notice.driverMayNotBeBack', { name: row.label }), lines: [errorText(e), t('notice.theValuesBelowAre')] };
        });
        actions.loadDriver('');
        reloadChangesIfLoaded();
      });
  },

  /** USB port finder: looks at where each mouse and keyboard is plugged in. Only reads. */
  checkPorts() {
    const s0 = getState();
    if (s0.usb.phase === 'running') return;
    if (!s0.real) {
      // Preview: Refresh acts as if the keyboard had been moved off the hub.
      const moved = s0.usb.report?.devices.some((d) => d.verdict === 'move') ?? false;
      update((s) => {
        s.usb = { phase: 'done', report: sampleUsb(moved), before: s.usb.report, checkedAt: new Date().toISOString(), error: '' };
      });
      return;
    }
    update((s) => { s.usb.phase = 'running'; s.usb.error = ''; });
    backend
      .usbPorts()
      .then((r) => update((s) => {
        s.usb = { phase: 'done', report: r, before: s.usb.report, checkedAt: new Date().toISOString(), error: '' };
      }))
      .catch((e) => update((s) => { s.usb.phase = s.usb.report ? 'done' : 'idle'; s.usb.error = errorText(e); }));
  },

  /** The Look page: reads the appearance settings. Only reads. */
  loadLook() {
    const s0 = getState();
    if (s0.look.phase === 'running' || s0.look.busy) return;
    if (!s0.real) {
      update((s) => { s.look.phase = 'done'; s.look.report ??= sampleLook(); s.look.error = ''; });
      return;
    }
    update((s) => { s.look.phase = 'running'; s.look.error = ''; });
    backend
      .look()
      .then((r) => update((s) => { s.look.report = r; s.look.phase = 'done'; }))
      .catch((e) => update((s) => { s.look.phase = s.look.report ? 'done' : 'idle'; s.look.error = errorText(e); }));
  },

  /** Turns one Look setting on. */
  lookSet(card) {
    const c = getState().look.report?.cards.find((x) => x.id === card);
    if (!c || c.state !== 'off') return;
    runLookChange(card, false);
  },

  /** Puts one Look setting back to how it was before TweakHawk. */
  lookUndo(card) {
    if (!getState().look.report?.cards.some((x) => x.id === card && x.ours)) return;
    runLookChange(card, true);
  },

  /** Background apps: reads Chrome's, Edge's and Discord's settings and
   *  Wallpaper Engine. Only reads. */
  loadApps() {
    const s0 = getState();
    if (s0.apps.phase === 'running' || s0.apps.busy) return;
    appsStale = false;
    if (!s0.real) {
      update((s) => { s.apps.phase = 'done'; s.apps.report ??= sampleApps(); s.apps.error = ''; });
      return;
    }
    update((s) => { s.apps.phase = 'running'; s.apps.error = ''; });
    backend
      .bgApps()
      .then((r) => update((s) => { s.apps.report = r; s.apps.phase = 'done'; }))
      .catch((e) => update((s) => { s.apps.phase = s.apps.report ? 'done' : 'idle'; s.apps.error = errorText(e); }));
  },

  /** A Background apps button, "card:choice". The graphics switches ask first. */
  appsSet(arg) {
    const [card, choice] = arg.split(':');
    if (!card || !choice) return;
    const c = getState().apps.report?.cards.find((x) => x.id === card);
    if (!c) return;
    if (ASKS_TWICE.includes(card)) {
      update((s) => { s.apps.confirm = card; s.apps.note = null; });
      return;
    }
    runAppsChange(card, choice);
  },

  /** "Yes, turn it off" for a graphics switch. */
  appsConfirm(card) {
    if (getState().apps.confirm !== card || !ASKS_TWICE.includes(card)) return;
    runAppsChange(card, 'off');
  },

  appsCancel() {
    update((s) => { s.apps.confirm = null; });
  },

  /** Puts one Background apps setting back to how it was before TweakHawk. */
  appsUndo(card) {
    if (!getState().apps.report?.cards.some((x) => x.id === card && x.ours)) return;
    runAppsChange(card, null);
  },

  /** Ticks or unticks a "Do this in the app" row. Only kept in TweakHawk. */
  appsStepDone(id) {
    if (!STEP_IDS.includes(id)) return;
    update((s) => {
      s.apps.done = s.apps.done.includes(id) ? s.apps.done.filter((x) => x !== id) : [...s.apps.done, id];
    });
    saveAppsDone();
  },

  /** Copies the scan as text for a bug report. */
  copyReport() {
    const s0 = getState();
    if (s0.scan.found.length === 0) return;
    const text = buildReport(s0);
    const done = (): void => update((s) => {
      s.reportText = '';
      s.notice = { tone: 'good', title: t('notice.reportCopied'), lines: [t('notice.pasteItIntoThe')] };
    });
    const failed = (): void => update((s) => { s.reportText = text; });
    if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).then(done, failed);
    else failed();
  },

  /** Game profiles: adds the game typed in the box, with the picked preset. */
  addProfile() {
    const s0 = getState();
    const exe = normalizeExe(s0.drafts.profileExe);
    if (!exe) {
      update((s) => { s.notice = { tone: 'bad', title: t('notice.thatNeedsToBe'), lines: [t('notice.typeTheGamesExe')] }; });
      return;
    }
    // Settings keep 30 profiles at most, so a 31st would vanish on restart.
    if (s0.settings.profiles.length >= 30 && !s0.settings.profiles.some((p) => p.exe === exe)) {
      update((s) => { s.notice = { tone: 'bad', title: t('notice.thatMakesTooMany'), lines: [t('notice.frameforgeKeepsUpTo')] }; });
      return;
    }
    update((s) => {
      s.settings.profiles = [...s.settings.profiles.filter((p) => p.exe !== exe), { exe, preset: s.drafts.profilePreset, gameMode: false, ...(s.twoGpus && !s.presets?.canApply ? { graphicsCard: true } : {}) }];
      s.drafts.profileExe = '';
    });
    saveSettings();
    actions.loadGameHealth('');
  },

  openGuide(exe) {
    update((s) => { s.openGuide = s.openGuide === exe ? '' : exe; });
  },

  removeProfile(exe) {
    update((s) => { s.settings.profiles = s.settings.profiles.filter((p) => p.exe !== exe); });
    saveSettings();
  },

  /** Game Profiles' health line: Game Mode, Efficiency Mode on the running
   *  game, and compatibility flags, for each saved game. Strictly read-only.
   *  Preview mode shows sample lines instead. */
  loadGameHealth() {
    const s0 = getState();
    if (!s0.real) return;
    const exes = s0.settings.profiles.map((p) => p.exe);
    const ask = ++gameHealthAsk;
    if (exes.length === 0) {
      update((s) => { s.gameHealth = []; s.gameHealthError = ''; });
      return;
    }
    backend
      .gameHealthCheck(exes)
      .then((lines) => { if (ask === gameHealthAsk) update((s) => { s.gameHealth = lines; s.gameHealthError = ''; }); })
      .catch((e) => { if (ask === gameHealthAsk) update((s) => { s.gameHealthError = errorText(e); }); });
  },

  toggleProfileGpu(exe) {
    flipProfile(exe, 'graphicsCard');
  },

  /** Compatibility tab: fullscreen optimizations off, from the next start. */
  toggleProfileFullscreen(exe) {
    flipProfile(exe, 'fullscreenOff');
  },

  /** Compatibility tab: high DPI override "Application", from the next start. */
  toggleProfileDpi(exe) {
    flipProfile(exe, 'dpiOverride');
  },

  toggleProfileGameMode(exe) {
    flipProfile(exe, 'gameMode');
  },

  setProfilePreset(arg) {
    if (['maxfps', 'balanced', 'quality'].includes(arg)) update((s) => { s.drafts.profilePreset = arg; });
  },

  /** Real fps test: is PresentMon in the tools folder?
   *  'manual' is the Check again button: it says what it found either way,
   *  so pressing it is never silent. The quiet look at every start only
   *  remembers the answer, so most people (who don't have PresentMon) don't
   *  get a red notice each time they open the app. */
  checkPresentMon(arg) {
    if (!getState().real) return;
    const manual = arg === 'manual';
    backend
      .presentMonStatus()
      .then((p) => update((s) => {
        s.presentMon = p;
        if (!manual) return;
        s.notice = p.found
          ? { tone: 'good', title: t('notice.presentMonFound'), lines: [] }
          : { tone: 'bad', title: t('notice.presentMonMissing'), lines: [t('results.setup.step2')] };
      }))
      .catch((e) => {
        if (manual) update((s) => { s.notice = errorNotice(t('notice.couldntLookForPresentmon'), e); });
      });
  },

  /** The button under the OneDrive tip. Opens Settings > Apps > Installed
   *  apps and nothing more: uninstalling stays the user's own step. */
  openInstalledApps() {
    if (!getState().real) {
      update((s) => { s.notice = { tone: 'good', title: t('notice.installedAppsPreview'), lines: [t('notice.inThisPreviewNothing')] }; });
      return;
    }
    backend.openInstalledApps().catch((e) => update((s) => { s.notice = errorNotice(t('notice.settingsDidntOpen'), e); }));
  },

  /** A "Open ... in Settings" button. Only a name from SETTINGS_PAGES goes
   *  to Rust, which keeps the addresses. Opening a page changes nothing. */
  openSettings(page) {
    if (!isSettingsPage(page)) return;
    if (!getState().real) {
      update((s) => { s.notice = { tone: 'good', title: t('notice.settingsPreview'), lines: [t('notice.inThisPreviewNothing')] }; });
      return;
    }
    backend.openSettingsPage(page).catch((e) => update((s) => { s.notice = errorNotice(t('notice.settingsDidntOpen'), e); }));
  },

  /** "Do it for me" on a manual step. Only the steps in DO_IT_FOR_ME, and
   *  only when the step is on the list from the last check. */
  doItForMe(id) {
    const s0 = getState();
    const step = s0.fixes.find((f) => f.id === id);
    if (!step || !canDoItForMe(s0, step) || isBusy(s0)) return;
    if (DO_IT_FOR_ME[id] === 'gameProfiles') {
      // Only games with no choice yet: a game you set to off stays off.
      const exes = profilesWithoutCard(s0);
      if (s0.settings.profiles.length === 0) {
        update((s) => {
          s.route = 'presets';
          s.notice = { tone: 'good', title: t('notice.gpuAddGames'), lines: [t('notice.gpuAddGamesLine')] };
        });
        return;
      }
      if (exes.length === 0) {
        update((s) => { s.notice = { tone: 'good', title: t('notice.gpuAllChosen'), lines: [] }; });
        return;
      }
      update((s) => {
        for (const p of s.settings.profiles) if (p.graphicsCard === undefined) p.graphicsCard = true;
        s.notice = { tone: 'good', title: t('notice.gpuProfilesOn'), lines: [t('notice.gpuProfilesLine', { list: exes.join(', ') })] };
      });
      saveSettings();
      return;
    }
    if (!s0.real) {
      update((s) => { s.notice = { tone: 'good', title: t('notice.doItPreview'), lines: [t('notice.inThisPreviewNothing')] }; });
      return;
    }
    update((s) => { s.busy = 'apply'; s.notice = null; });
    restorePointFirst(s0.settings.restorePoint)
      .then(async (restoreNotes) => {
        const r = await backend.apply([id], [], [], null, null);
        const done = (r.appliedIds ?? []).includes(id) || (r.unchangedIds ?? []).includes(id);
        const notice: Notice = {
          tone: done ? 'good' : 'bad',
          title: done ? t('notice.doItDone', { name: step.title }) : t('notice.doItFailed', { name: step.title }),
          lines: [...restoreNotes, ...r.problems, ...r.notes, ...(done ? [t('notice.doItUndo')] : [])],
        };
        update((s) => {
          s.busy = null;
          s.notice = notice;
          recordResults(s.fixResults, { applied: r.appliedIds, unchanged: r.unchangedIds, failed: r.failedIds }, Date.now());
        });
        saveFixResults();
        if (done) await realScan(step.title, r.applied.length, true);
      })
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.doItFailed', { name: step.title }), e);
      }));
  },

  /** "Skip" on a manual step: it moves to the skipped list. Changes nothing on the PC. */
  skipStep(id) {
    // Only a manual step that is on the list from this check.
    if (!/^[a-z0-9-]{1,40}$/.test(id) || !getState().fixes.some((f) => f.id === id && f.infoOnly)) return;
    update((s) => {
      const list = s.settings.skippedSteps;
      if (!list.includes(id)) s.settings.skippedSteps = [...list, id].slice(-60);
    });
    saveSettings();
  },

  /** "Bring back" on a skipped step. */
  unskipStep(id) {
    update((s) => { s.settings.skippedSteps = s.settings.skippedSteps.filter((x) => x !== id); });
    saveSettings();
  },

  openToolsFolder() {
    if (!getState().real) return;
    backend.openToolsFolder().catch((e) => update((s) => { s.notice = errorNotice(t('notice.theFolderDidntOpen'), e); }));
  },

  setFpsSeconds(arg) {
    const n = Number(arg);
    if ([30, 60, 120].includes(n)) update((s) => { s.drafts.fpsSeconds = n; });
  },

  runFpsTest() {
    const s0 = getState();
    if (!s0.real || isBusy(s0)) return;
    const game = normalizeExe(s0.drafts.fpsGame);
    if (!game) {
      update((s) => { s.notice = { tone: 'bad', title: t('notice.whichGame'), lines: [t('notice.typeTheGamesExe2')] }; });
      return;
    }
    update((s) => { s.fpsTest = 'running'; s.notice = null; });
    backend
      .fpsTest(game, s0.drafts.fpsSeconds)
      .then((r) => {
        update((s) => {
          const date = new Date().toISOString();
          const run = { ...r, id: newRunId(s.fpsRuns, date), name: nameForRun(s.fpsRuns, r, s.drafts.fpsName), date };
          s.fpsRuns = [...s.fpsRuns, run];
          // Keep or Revert now shows for this test, so it's the way back.
          if (s.applyBanner && keepOrRevertShows(s.fpsRuns, run)) s.applyBanner = null;
          s.drafts.fpsName = '';
          // Show the new test next to the game's first one.
          s.compare = { a: '', b: '' };
          const lines = [t('notice.fpsWorst', { fps: Math.round(r.low1Fps), frames: r.frames })];
          if (r.frameGen === 'seen' && r.renderedFps !== undefined) lines.push(t('notice.fpsRendered', { fps: Math.round(r.renderedFps) }));
          else if (r.frameGen === 'likely') lines.push(t('notice.fpsLikely'));
          if (r.diagnosis) lines.push(r.diagnosis.title + '.');
          s.notice = { tone: 'good', title: t('notice.fpsResult', { name: run.name, game: r.game, fps: Math.round(r.avgFps) }), lines };
        });
        saveFpsRuns();
      })
      .catch((e) => update((s) => { s.notice = errorNotice(t('notice.theFpsTestDidnt'), e); }))
      .finally(() => update((s) => { s.fpsTest = 'idle'; }));
  },

  /** Removes one saved fps test. Only the app's own list; nothing on Windows changes. */
  deleteFpsRun(arg) {
    const s0 = getState();
    const run = s0.fpsRuns.find((r) => r.id === arg);
    if (!run) return;
    removedRun = { run, at: s0.fpsRuns.indexOf(run), a: s0.compare.a === arg, b: s0.compare.b === arg };
    update((s) => {
      s.fpsRuns = s.fpsRuns.filter((r) => r.id !== arg);
      if (s.compare.a === arg) s.compare.a = '';
      if (s.compare.b === arg) s.compare.b = '';
      s.notice = { tone: 'good', title: t('notice.runRemoved', { name: run.name, game: run.game }), lines: [], undo: { label: t('notice.undoRemove'), action: 'undoRemoveRun' } };
    });
    if (s0.real) saveFpsRuns();
  },

  /** Undo on the "Removed" notice: the test comes back where it was. */
  undoRemoveRun() {
    const back = removedRun;
    removedRun = null;
    if (!back || getState().fpsRuns.some((r) => r.id === back.run.id)) return;
    update((s) => {
      s.fpsRuns.splice(Math.min(back.at, s.fpsRuns.length), 0, back.run);
      if (back.a && !s.compare.a) s.compare.a = back.run.id;
      if (back.b && !s.compare.b) s.compare.b = back.run.id;
      s.notice = { tone: 'good', title: t('notice.runRestored', { name: back.run.name, game: back.run.game }), lines: [] };
    });
    if (getState().real) saveFpsRuns();
  },

  /** "Compare two tests": which test is A, and which is B. */
  pickRunA(arg) {
    if (getState().fpsRuns.some((r) => r.id === arg)) update((s) => { s.compare.a = arg; });
  },
  pickRunB(arg) {
    if (getState().fpsRuns.some((r) => r.id === arg)) update((s) => { s.compare.b = arg; });
  },

  /** Browser preview only: shows what the scan says on another kind of PC. */
  previewPc(arg) {
    const s0 = getState();
    if (s0.real || isBusy(s0)) return;
    const base = initialState();
    const pc = samplePcs[arg];
    if (arg !== 'desktop' && !pc) return;
    sampleOriginals.clear();
    update((s) => {
      s.samplePc = arg;
      s.openPreset = '';
      // Another PC's fixes: no "yes" from the last one carries over.
      s.recycleOk = undefined;
      s.shaderOk = undefined;
      s.notice = null;
      if (pc) {
        s.scan = { phase: 'done', found: withSources(pc.checks).map((c) => ({ ...c })) };
        s.fixes = pc.fixes.map((f) => ({ ...f }));
        s.presets = structuredClone(pc.presets);
        s.driver = { phase: 'done', panel: sampleDriverPanel(pc.presets.vendor, pc.presets.maxRefreshHz), error: '', busyKey: '' };
        s.twoGpus = pc.twoGpus;
        // A game the app set to use the graphics card, so the list shows.
        s.gpuChoices = pc.twoGpus ? ['C:\\Program Files (x86)\\Steam\\steamapps\\common\\Counter-Strike Global Offensive\\game\\bin\\win64\\cs2.exe'] : [];
        s.compatChoices = base.compatChoices.map((c) => ({ ...c, flags: [...c.flags] }));
        s.pc = { ...base.pc, name: pc.device === 'desktop' ? 'DESKTOP-SAMPLE' : 'LAPTOP-SAMPLE', kind: pc.kind, cpu: pc.cpu, gpu: pc.gpu, ram: pc.ram, storage: '512 GB NVMe SSD' };
      } else {
        s.scan = base.scan;
        s.fixes = base.fixes;
        s.presets = base.presets;
        s.driver = base.driver;
        s.twoGpus = base.twoGpus;
        s.gpuChoices = base.gpuChoices;
        s.compatChoices = base.compatChoices;
        s.pc = base.pc;
      }
      s.lastScan = { date: new Date().toISOString(), score: scoreFrom(s.scan.found) };
      s.reportText = '';
    });
  },

  /** Closes the first-run welcome. "scan" also starts the first check. */
  dismissWelcome(arg) {
    update((s) => { s.welcome = false; s.route = 'home'; });
    saveWelcomed();
    if (arg === 'scan') actions.startScan('');
  },

  /** Opens "How to use TweakHawk". "start" begins at step 1, otherwise it
   *  opens where it was left. From the welcome, it closes the welcome too. */
  openHowTo(arg) {
    const s0 = getState();
    if (s0.applyConfirm) return;
    if (s0.welcome) saveWelcomed();
    update((s) => {
      s.welcome = false;
      s.howToOpen = true;
      if (arg === 'start') s.howToStep = 0;
    });
  },

  /** Next, Back, or a step's dot (its number, from 0). */
  howToStep(arg) {
    update((s) => {
      if (arg === 'next') s.howToStep = guideIndex(s.howToStep + 1);
      else if (arg === 'back') s.howToStep = guideIndex(s.howToStep - 1);
      else if (/^\d+$/.test(arg)) s.howToStep = guideIndex(Number(arg));
    });
  },

  closeHowTo() {
    update((s) => { s.howToOpen = false; });
  },

  /** "Take me there": closes the guide and opens the step's screen. Reading
   *  only, like the top bar. The guide opens on the same step next time. */
  howToGo() {
    const step = GUIDE_STEPS[guideIndex(getState().howToStep)];
    update((s) => { s.howToOpen = false; });
    if (step.area) actions.setSettingsArea(step.area);
    if (step.go) actions.go(step.go);
  },

  dismissNotice() {
    update((s) => { s.notice = null; });
  },

  toggleGameMode() {
    const s0 = getState();
    // The same rules in the preview and the app: not during a check, and not
    // on when both things Game mode does are turned off in Settings.
    if (isBusy(s0)) return;
    const turnOn = !s0.gameMode;
    if (turnOn && !gameModeDoesSomething(s0.settings)) {
      // Nothing to switch, so it stays off: nothing on the PC would show it as on.
      update((s) => { s.gameModeNote = t('notice.thePowerPlanAnd'); });
      return;
    }
    if (!s0.real) {
      // The sample's counts, so the preview says what the app would. With
      // Calm apps off in Settings, no apps are calmed.
      const n = s0.settings.gameModeCalmApps ? SAMPLE_CALMED : 0;
      update((s) => {
        s.gameMode = turnOn;
        s.gameModeNote = turnOn ? '' : t('home.gm.sampleBack');
        s.gameModeCounts = turnOn ? { calmed: n, restored: 0 } : { calmed: 0, restored: n };
      });
      return;
    }
    update((s) => { s.busy = 'gameMode'; });
    backend
      .gameMode(turnOn, gameModeOptions())
      .then((r) => {
        // Your own choice now: a running game's profile won't turn it off
        // later. Only once it really switched: a failed switch changes nothing.
        if (r.on !== s0.gameMode) gameModeSwitchedByHand();
        update((s) => { s.gameMode = r.on; s.gameModeNote = r.note; s.gameModeCounts = gameModeCounts(r); });
      })
      .catch((e) => update((s) => { s.notice = errorNotice(t('notice.gameModeDidntSwitch'), e); }))
      .finally(() => update((s) => { s.busy = null; }));
  },

  startScan() {
    // Never check halfway through a change: the result would be wrong, and
    // the check that the change runs afterwards would be skipped.
    if (isBusy(getState())) return;
    // Wait until we know whether this is the real app, so a click during
    // start-up never runs the pretend scan inside the real app.
    void connect().then((real) => {
      if (real) void realScan(t('notice.checkFromThisSession'));
      else sampleScan();
    });
  },
  toggleFix(id) {
    update((s) => {
      const fix = s.fixes.find((f) => f.id === id);
      if (fix && !fix.infoOnly) fix.selected = !fix.selected;
      // Unticking the shader reset takes back its "Yes, reset them" too.
      if (fix?.id === SHADER_RESET && !fix.selected) s.shaderOk = undefined;
      // So does unticking the Recycle Bin.
      if (fix?.id === 'recycle-bin' && !fix.selected) s.recycleOk = undefined;
    });
  },

  /** One app under "Choose startup apps to disable". */
  toggleStartupApp(id) {
    update((s) => {
      // By id, not name: the same name can start from two places.
      const app = s.fixes.find((f) => f.id === 'startup')?.apps?.find((a) => a.id === id);
      // Apps installed for all users can't be changed without admin, so they stay off.
      if (app && !(s.real && app.needsAdmin && !s.isAdmin)) app.selected = !app.selected;
    });
  },

  /** One task under "Choose scheduled tasks to turn off". */
  toggleTask(id) {
    update((s) => {
      const task = s.fixes.find((f) => f.id === 'sched-tasks')?.tasks?.find((x) => x.id === id);
      // Every task needs admin, so without it they stay off.
      if (task && !(s.real && !s.isAdmin)) task.selected = !task.selected;
    });
  },

  /** The second box under "Empty the Recycle Bin": yes to this size. */
  toggleRecycleOk() {
    update((s) => {
      const bin = s.fixes.find((f) => f.id === 'recycle-bin');
      if (!bin?.bytes) return;
      s.recycleOk = s.recycleOk === bin.bytes ? undefined : bin.bytes;
    });
  },

  /** The second box under "Reset GPU shader caches": yes to this size. */
  toggleShaderOk() {
    update((s) => {
      const c = s.fixes.find((f) => f.id === SHADER_RESET);
      if (!c?.bytes || !c.selected) return;
      s.shaderOk = s.shaderOk === c.bytes ? undefined : c.bytes;
    });
  },

  /** A filter pill on Fixes. Only changes what shows, never what's picked. */
  setFixFilter(arg) {
    if (!(FIX_FILTERS as string[]).includes(arg)) return;
    update((s) => { s.fixFilter = arg as FixFilter; });
  },

  /** Empties the search on Fixes and shows every fix again. */
  clearFixSearch() {
    update((s) => { s.fixQuery = ''; s.fixFilter = 'all'; });
  },

  /** Opens or closes "Already set or doesn't apply". */
  toggleNotOffered() {
    update((s) => { s.notOfferedOpen = !s.notOfferedOpen; });
  },

  /** Opens or closes the Advanced group on Fixes. Only what shows changes:
   *  nothing is picked or unpicked. */
  toggleAdvanced() {
    update((s) => { s.advancedOpen = !s.advancedOpen; });
  },

  /** Apply, a GPU preset or Restore my setup: "Back up before applying?"
   *  first, unless the person turned the reminder off. arg is "fixes",
   *  "restore" or "preset:<id>". Nothing runs while something else is busy. */
  askApply(arg) {
    const s0 = getState();
    if (isBusy(s0) || s0.applyConfirm || s0.welcome) return;
    const what = readConfirmArg(s0, arg);
    if (!what) return;
    if (!s0.settings.applyReminder) {
      runConfirmed(what.kind, what.arg);
      return;
    }
    update((s) => { s.applyConfirm = { ...what, hide: false }; });
  },

  /** Closes the dialog. Nothing changes (the restore point switch is the
   *  Settings one, so it stays as it was set). */
  cancelApply() {
    if (!getState().applyConfirm) return;
    update((s) => { s.applyConfirm = null; });
  },

  /** "Also create a Windows Restore Point first": the Settings switch. */
  confirmRestorePoint() {
    if (!getState().applyConfirm) return;
    update((s) => { s.settings.restorePoint = !s.settings.restorePoint; });
    saveSettings();
  },

  /** "Don't show this reminder again": saved only on Back up & apply. */
  confirmHide() {
    if (!getState().applyConfirm) return;
    update((s) => { if (s.applyConfirm) s.applyConfirm.hide = !s.applyConfirm.hide; });
  },

  /** "Back up & apply": closes the dialog and runs what it was opened for,
   *  the same way as before (backup first, read back from Windows). */
  confirmApply() {
    const s0 = getState();
    const c = s0.applyConfirm;
    if (!c || isBusy(s0)) return;
    update((s) => {
      s.applyConfirm = null;
      if (c.hide) s.settings.applyReminder = false;
    });
    if (c.hide) saveSettings();
    runConfirmed(c.kind, c.arg);
  },

  /** "Looks good, keep it": closes the banner. The backup stays. */
  bannerKeep() {
    if (!getState().applyBanner) return;
    update((s) => {
      s.applyBanner = null;
      s.notice = { tone: 'good', title: t('banner.kept'), lines: [t('banner.keptLine')] };
    });
  },

  /** "Undo changes": puts back only what the last Apply or preset changed,
   *  with the same revert as Keep or Revert (backup, read-back). Cleaned-up
   *  files can't come back, so they're left as they are. */
  bannerUndo() {
    const s0 = getState();
    const b = s0.applyBanner;
    if (!b || isBusy(s0)) return;
    if (!bannerCanUndo(b)) {
      update((s) => { s.applyBanner = null; });
      return;
    }
    if (!s0.real) {
      // Preview: only a preset can be on (Fixes don't run here).
      if (b.preset) actions.undoPreset('');
      update((s) => { s.applyBanner = null; });
      return;
    }
    const what = [...b.fixes.map(fixName), ...(b.preset ? [t('banner.thePreset')] : [])].join(', ');
    update((s) => { s.busy = 'revert'; s.notice = null; });
    backend
      .revertChanges(b.fixes, b.preset)
      .then(async (r) => {
        const notes = r.notes ?? [];
        // Settings Undo couldn't put back stay in the backup. The report
        // names settings, not fixes, so the banner stays for another try
        // and the chips stay as they are.
        const left = !r.nothingToUndo && r.left.length > 0;
        update((s) => {
          s.busy = null;
          if (!left) {
            s.applyBanner = null;
            for (const id of b.fixes) delete s.fixResults[id];
          }
          if (b.preset && s.presets && !r.nothingToUndo) delete s.presets.applied;
          if (r.nothingToUndo) {
            s.notice = revertNothingNotice(notes);
          } else if (r.left.length === 0) {
            s.notice = { tone: 'good', title: t('banner.undone'), lines: [t('notice.revertDoneLine', { list: what }), ...notes] };
          } else {
            s.notice = undoLeftNotice(r, notes);
          }
        });
        saveFixResults();
        if (!r.nothingToUndo) {
          if (b.preset) {
            gpuChangedByHand();
            refreshGpuChoices();
          }
          await realScan(t('banner.history'), 0, true);
        }
      })
      // The banner stays, so Undo can be tried again.
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.revertDidntRun'), e);
      }));
  },

  /** Applies every fix that's switched on. Real app only. */
  applyFixes() {
    const s0 = getState();
    if (!s0.real || isBusy(s0)) return;
    const startup = s0.fixes.find((f) => f.id === 'startup')?.apps?.filter((a) => a.selected).map((a) => a.id) ?? [];
    const tasks = s0.fixes.find((f) => f.id === 'sched-tasks')?.tasks?.filter((x) => x.selected).map((x) => x.id) ?? [];
    // "Startup apps" or "Scheduled tasks" with every item unticked has
    // nothing to do, so leave it out, and so does the Recycle Bin without
    // the second box ticked for the size shown, and so does the shader cache
    // reset. None for a check the person ignored: those aren't on the screen.
    const recycle = recycleConfirmed(s0);
    const shader = shaderConfirmedBytes(s0);
    const picked = shownFixes(s0).filter((f) => f.selected && !f.infoOnly && !(f.id === 'startup' && startup.length === 0) && !(f.id === 'sched-tasks' && tasks.length === 0) && !(f.id === 'recycle-bin' && recycle === null) && !(f.id === SHADER_RESET && shader === null));
    if (picked.length === 0) return;
    const before = shownScore(s0);

    update((s) => { s.busy = 'apply'; s.notice = null; });
    restorePointFirst(s0.settings.restorePoint)
      .then(async (restoreNotes) => {
        const r = await backend.apply(
          picked.map((f) => f.id),
          startup,
          picked.some((f) => f.id === 'sched-tasks') ? tasks : [],
          picked.some((f) => f.id === 'recycle-bin') ? recycle : null,
          picked.some((f) => f.id === SHADER_RESET) ? shader : null,
        );
        // The Windows side reads every change back, so "applied" only holds
        // fixes Windows really kept. Anything else is in "problems".
        const n = r.applied.length;
        // Fixes Windows was already set for changed nothing, and didn't fail.
        const unchanged = r.unchanged?.length ?? 0;
        // Count fixes, not lines: one fix can add a line per startup app.
        const failed = Math.max(0, picked.length - n - unchanged);
        const applyNotice: Notice = {
          tone: n > 0 || (unchanged > 0 && failed === 0) ? 'good' : 'bad',
          title: n === 0 && unchanged > 0 && failed === 0 ? t('notice.fixesAlreadySet') : fixTitle(n, failed),
          lines: [...restoreNotes, ...r.problems, ...r.notes],
        };
        update((s) => {
          s.busy = null;
          s.notice = applyNotice;
          // A reset or an emptied bin is asked for each time, never carried over.
          s.shaderOk = undefined;
          s.recycleOk = undefined;
          // Each fix's own result, from the Windows side's read-back, for the
          // chips on Fixes.
          recordResults(s.fixResults, { applied: r.appliedIds, unchanged: r.unchangedIds, failed: r.failedIds }, Date.now());
          // Keep or Undo: only what Windows changed this time.
          s.applyBanner = bannerAfterFixes(s.applyBanner, r.appliedIds, picked);
        });
        saveFixResults();
        // Check again so the score shows what changed.
        const after = await realScan(n > 0 ? r.applied.join(', ') : t('notice.checkAfterFixes'), n, true);
        // Only into Apply's own notice: another one (an fps test that ended
        // during the check) may be showing now, and these lines aren't about it.
        if (after !== null && n > 0 && getState().notice === applyNotice) {
          update((s) => {
            applyNotice.lines.unshift(t('notice.scoreWent', { before, after }));
            // A second, separate check: the fresh scan shouldn't still offer a
            // fix that was just applied. If it does, say so instead of hiding it.
            const still = stillNeeded(picked, s.fixes);
            if (still.length > 0) {
              applyNotice.lines.push(t('notice.stillNeeded', { list: still.join(', ') }));
            }
          });
        }
      })
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.fixesWerentApplied'), e);
      }));
  },

  /** Puts back every setting TweakHawk changed. Real app only. */
  undoAll() {
    const s0 = getState();
    if (!s0.real || isBusy(s0)) return;
    update((s) => { s.busy = 'undo'; s.notice = null; });
    backend
      .undo()
      .then(async (r) => {
        update((s) => {
          // Stays busy until the check afterwards has started, so no other
          // change or check can slip in between.
          if (r.nothingToUndo) s.busy = null;
          // What a part left as it is on purpose, so the person knows why.
          const notes = r.notes ?? [];
          if (r.nothingToUndo) {
            s.notice = { tone: 'good', title: t('notice.nothingToUndo'), lines: notes.length ? notes : [t('notice.frameforgeHasntChangedAny')] };
          } else if (r.left.length === 0) {
            s.notice = { tone: 'good', title: t('notice.everythingIsBackHow'), lines: [(r.restored === 1 ? t('notice.undoRestored1') : t('notice.undoRestored', { n: r.restored })), ...notes] };
          } else {
            s.notice = undoLeftNotice(r, notes);
          }
        });
        if (!r.nothingToUndo) {
          // Undo all puts back every fix TweakHawk applied, so no "Applied"
          // chip is true any more.
          update((s) => { s.fixResults = {}; s.applyBanner = null; });
          saveFixResults();
          // Undo all put the GPU back too: a running game's profile has
          // nothing left to put back there when the game closes.
          gpuChangedByHand();
          refreshGpuChoices();
          // Undo can turn Game mode's parts off too: show what the PC says now.
          const on = await backend.gameModeIsOn().catch(() => getState().gameMode);
          update((s) => {
            s.busy = null;
            if (s.gameMode !== on) {
              s.gameMode = on;
              s.gameModeNote = '';
            }
          });
          // Started straight away, with nothing awaited in between, so the
          // check is running before anything else can start.
          // The check afterwards reads the driver panel again (Undo all puts it back too).
          await realScan(t('notice.undo'), 0, true);
          // Undo all takes TweakHawk off the startup list too, if it put
          // it there. Read after the check, so the check starts first.
          refreshStartup();
        }
      })
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.undoDidntRun'), e);
      }));
  },

  /** Keep or Revert: puts back only the fixes (and the GPU preset) that
   *  changed between the compared tests A and B, when B didn't measurably
   *  help. Only for the newest test, so nothing changed since is touched. */
  revertChanges(arg) {
    const s0 = getState();
    if (isBusy(s0)) return;
    const pair = pickedPair(s0.fpsRuns, s0.compare);
    if (!pair || pair[1].id !== arg || s0.fpsRuns[s0.fpsRuns.length - 1]?.id !== arg) return;
    const p = proofFor(pair[0], pair[1]);
    if (!p || p.verdict !== 'revert' || (p.fixes.length === 0 && !p.preset)) return;
    // The preset goes back only if it is still the one test B ran with. A
    // preset picked or a driver setting changed by hand since B wasn't
    // tested, so Revert leaves it alone.
    // (The preview's sample tests weren't run with its sample preset, so
    // this only applies in the app.)
    const presetMoved = s0.real && p.preset && (s0.presets?.applied ?? null) !== (pair[1].tags?.preset ?? null);
    const preset = p.preset && !presetMoved;
    const movedLine = presetMoved ? [t('notice.revertPresetMovedLine')] : [];
    if (p.fixes.length === 0 && !preset) {
      update((s) => { s.notice = { tone: 'bad', title: t('notice.revertPresetMoved'), lines: movedLine }; });
      return;
    }
    const what = [...p.fixes.map(fixName), ...(preset ? [t('proof.thePreset', { name: presetName(pair[1].tags?.preset) })] : [])].join(', ');
    if (!s0.real) {
      update((s) => { s.notice = { tone: 'good', title: t('notice.revertPreview'), lines: [t('notice.revertPreviewLine', { list: what }), ...movedLine] }; });
      return;
    }
    update((s) => { s.busy = 'revert'; s.notice = null; });
    backend
      .revertChanges(p.fixes, preset)
      .then(async (r) => {
        const notes = r.notes ?? [];
        update((s) => {
          s.busy = null;
          // Reverted fixes lose their "Applied" chip, so the next check
          // doesn't call them "changed back since".
          if (!r.nothingToUndo) for (const id of p.fixes) delete s.fixResults[id];
          if (r.nothingToUndo) {
            s.notice = revertNothingNotice(notes);
          } else if (r.left.length === 0) {
            s.notice = { tone: 'good', title: t('notice.revertDone'), lines: [t('notice.revertDoneLine', { list: what }), ...movedLine, ...notes] };
          } else {
            s.notice = undoLeftNotice(r, notes);
          }
        });
        saveFixResults();
        if (!r.nothingToUndo) {
          // What the banner offered to undo may be back already.
          update((s) => { s.applyBanner = null; });
          if (preset) {
            gpuChangedByHand();
            refreshGpuChoices();
          }
          // Check again, so the screens show what Windows has now.
          await realScan(t('notice.revertHistory'), 0, true);
        }
      })
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.revertDidntRun'), e);
      }));
  },

  /** Drift Guard: saves what a fresh, read-only check finds as "My
   *  Known-Good Setup". Changes nothing in Windows. */
  saveKnownGood() {
    const s0 = getState();
    if (isBusy(s0) || s0.scan.phase !== 'done') return;
    if (!s0.real) {
      update((s) => {
        s.knownGood = { savedAt: Math.floor(Date.now() / 1000), score: s.lastScan.score, checks: s.scan.found.length };
        s.drift = null;
        s.driftOpen = false;
        s.notice = { tone: 'good', title: t('notice.knownGoodSaved'), lines: [t('notice.knownGoodPreviewLine')] };
      });
      return;
    }
    update((s) => { s.busy = 'knownGood'; s.notice = null; });
    backend
      .saveKnownGood()
      .then((info) => update((s) => {
        s.busy = null;
        s.knownGood = info;
        s.drift = null;
        s.driftOpen = false;
        s.notice = { tone: 'good', title: t('notice.knownGoodSaved'), lines: [(info.checks === 1 ? t('notice.knownGoodSavedLine1') : t('notice.knownGoodSavedLine', { n: info.checks }))] };
      }))
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.knownGoodNotSaved'), e);
      }));
  },

  /** Deletes the saved copy. Changes nothing in Windows. */
  forgetKnownGood() {
    const s0 = getState();
    if (isBusy(s0) || !s0.knownGood) return;
    const done = (): void => update((s) => {
      s.busy = null;
      s.knownGood = null;
      s.drift = null;
      s.driftOpen = false;
      s.notice = { tone: 'good', title: t('notice.knownGoodForgotten'), lines: [] };
    });
    if (!s0.real) {
      done();
      return;
    }
    update((s) => { s.busy = 'knownGood'; s.notice = null; });
    backend
      .forgetKnownGood()
      .then(done)
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.knownGoodNotForgotten'), e);
      }));
  },

  /** Opens or closes what "Restore my setup" will change. Only shows. */
  toggleDriftRestore() {
    if (!getState().drift) return;
    update((s) => { s.driftOpen = !s.driftOpen; });
  },

  /** "Restore my setup": the normal fixes and preset, each with its backup
   *  first and read-back from Windows, then a fresh check. */
  restoreSetup() {
    const s0 = getState();
    const d = s0.drift;
    if (!d || isBusy(s0) || !s0.driftOpen) return;
    const fixes = restorableFixes(s0);
    const card = d.preset ? s0.presets?.presets.find((p) => p.id === d.preset) : undefined;
    if (fixes.length === 0 && !card) return;
    const what = [...fixes.map((f) => f.title), ...(card ? [t('proof.thePreset', { name: card.name })] : [])];
    if (!s0.real) {
      update((s) => {
        s.drift = null;
        s.driftOpen = false;
        s.notice = { tone: 'good', title: t('notice.restorePreview'), lines: [t('notice.restorePreviewLine', { list: what.join(', ') })] };
      });
      return;
    }
    update((s) => { s.busy = 'restore'; s.notice = null; });
    const restore = restorePointFirst(s0.settings.restorePoint);
    // Set once the fixes ran: if the preset fails after that, the notice
    // says the setup may be partly restored and keeps the fixes' lines.
    let ranFixes: string[] | null = null;
    restore
      .then(async (notes) => {
        const lines = [...notes];
        let applied = 0;
        // Fixes only, for Results: preset settings aren't fixes.
        let fixesApplied = 0;
        // Fixes Windows already had: nothing to do, and nothing went wrong.
        let unchanged = 0;
        let problems = 0;
        if (fixes.length > 0) {
          // No startup apps, tasks, Recycle Bin or shader reset: those are
          // never part of Restore my setup.
          const r = await backend.apply(fixes.map((f) => f.id), [], [], null, null);
          applied += r.applied.length;
          fixesApplied = r.appliedIds?.length ?? r.applied.length;
          unchanged += r.unchanged?.length ?? 0;
          problems += r.problems.length;
          lines.push(...r.problems, ...r.notes);
          ranFixes = lines;
          // Chips and Keep or Undo, the same as Apply on Fixes.
          update((s) => {
            recordResults(s.fixResults, { applied: r.appliedIds, unchanged: r.unchangedIds, failed: r.failedIds }, Date.now());
            s.applyBanner = bannerAfterFixes(s.applyBanner, r.appliedIds, fixes);
          });
          saveFixResults();
        }
        if (card) {
          const r = await backend.applyPreset(card.id);
          applied += r.applied.length;
          problems += r.problems.length;
          lines.push(...r.problems, ...r.notes);
          if (r.applied.length > 0) {
            gpuChangedByHand();
            update((s) => {
              if (s.presets) s.presets.hasBackup = true;
              s.applyBanner = bannerAfterPreset(s.applyBanner);
            });
          }
        }
        const notice: Notice = applied > 0 || (unchanged > 0 && problems === 0)
          ? { tone: 'good', title: t('notice.restoreDone'), lines: [t('notice.restoreDoneLine', { list: what.join(', ') }), ...lines] }
          : { tone: 'bad', title: t('notice.restoreNothing'), lines };
        update((s) => { s.busy = null; s.driftOpen = false; s.notice = notice; });
        await realScan(t('notice.restoreHistory'), fixesApplied, true);
      })
      .catch(async (e) => {
        const partly = ranFixes;
        update((s) => {
          s.busy = null;
          s.notice = partly
            ? { tone: 'bad', title: t('notice.restoreMaybePartly'), lines: [...partly, errorText(e)] }
            : errorNotice(t('notice.restoreDidntRun'), e);
        });
        // Part of it may have run, so check what Windows has now.
        await realScan(t('notice.restoreHistory'), 0, true);
      });
  },

  /** Opens or closes "What will this change?" under a fix or preset. Only shows. */
  togglePreview(id) {
    if (!/^(fix|preset)-[a-z0-9-]+$/.test(id)) return;
    update((s) => {
      s.openPreview = s.openPreview.includes(id) ? s.openPreview.filter((x) => x !== id) : [...s.openPreview, id];
    });
  },

  /** After a crash or power cut with Game mode on: turns it off, which puts
   *  the power plan and calmed apps back from the saved copy. */
  recoverGameMode() {
    const s0 = getState();
    if (!s0.needsRecovery || isBusy(s0)) return;
    if (!s0.real) {
      update((s) => { s.needsRecovery = false; s.gameMode = false; s.notice = { tone: 'good', title: t('notice.gameModeIsOff'), lines: [t('notice.inTheAppThis2')] }; });
      return;
    }
    update((s) => { s.busy = 'gameMode'; });
    backend
      .gameMode(false, gameModeOptions())
      .then((r) => {
        gameModeSwitchedByHand();
        update((s) => {
          s.gameMode = r.on;
          s.gameModeNote = r.note;
          s.gameModeCounts = gameModeCounts(r);
          s.needsRecovery = r.on;
          s.notice = r.on
            ? { tone: 'bad', title: t('notice.gameModeDidntTurn'), lines: [r.note].filter(Boolean) }
            : { tone: 'good', title: t('notice.everythingGameModeChanged'), lines: [r.note].filter(Boolean) };
        });
      })
      .catch((e) => update((s) => { s.notice = errorNotice(t('notice.gameModeDidntTurn'), e); }))
      .finally(() => update((s) => { s.busy = null; }));
  },

  /** Keeps Game mode on after an unclean exit. It still turns off as usual. */
  dismissRecovery() {
    update((s) => { s.needsRecovery = false; });
  },

  /** Puts Windows' own graphics choice back for one game TweakHawk set. */
  removeGpuChoice(path) {
    const s0 = getState();
    if (!s0.gpuChoices.includes(path) || isBusy(s0)) return;
    const name = path.split(/[\\/]/).pop() || path;
    if (!s0.real) {
      update((s) => { s.gpuChoices = s.gpuChoices.filter((p) => p !== path); s.notice = { tone: 'good', title: t('notice.gpuChoiceBackPreview', { name }), lines: [] }; });
      return;
    }
    update((s) => { s.busy = 'profile'; });
    backend
      .removeGpuChoice(path)
      .then(() => update((s) => {
        s.gpuChoices = s.gpuChoices.filter((p) => p !== path);
        s.notice = { tone: 'good', title: t('notice.gpuChoiceBack', { name }), lines: [t('notice.gpuChoiceNextStart')] };
      }))
      .catch((e) => update((s) => { s.notice = { tone: 'bad', title: t('notice.gpuChoiceNotBack', { name }), lines: [errorText(e)] }; }))
      .finally(() => {
        update((s) => { s.busy = null; });
        refreshGpuChoices();
      });
  },

  /** Takes TweakHawk's Compatibility flags off one game, nothing else. */
  removeCompatChoice(path) {
    const s0 = getState();
    if (!s0.compatChoices.some((c) => c.path === path) || isBusy(s0)) return;
    const name = path.split(/[\\/]/).pop() || path;
    if (!s0.real) {
      update((s) => { s.compatChoices = s.compatChoices.filter((c) => c.path !== path); s.notice = { tone: 'good', title: t('notice.compatBackPreview', { name }), lines: [] }; });
      return;
    }
    update((s) => { s.busy = 'profile'; });
    backend
      .removeCompatChoice(path)
      .then(() => update((s) => {
        s.compatChoices = s.compatChoices.filter((c) => c.path !== path);
        s.notice = { tone: 'good', title: t('notice.compatBack', { name }), lines: [t('notice.gpuChoiceNextStart')] };
      }))
      .catch((e) => update((s) => { s.notice = { tone: 'bad', title: t('notice.compatNotBack', { name }), lines: [errorText(e)] }; }))
      .finally(() => {
        update((s) => { s.busy = null; });
        refreshGpuChoices();
      });
  },

  /** Picks which preset card is open on the GPU presets screen. */
  openPreset(id) {
    update((s) => {
      if (s.presets?.presets.some((p) => p.id === id)) s.openPreset = id;
    });
  },

  /** Applies Most fps, Balanced or Best looks. Saves the old settings first (Rust side). */
  applyPreset(id) {
    const s0 = getState();
    const card = s0.presets?.presets.find((p) => p.id === id);
    if (!card || isBusy(s0)) return;
    if (!s0.real) {
      // Preview: pretend, so you can see how Apply and Undo feel.
      update((s) => {
        if (s.presets) s.presets.applied = id;
        s.applyBanner = bannerAfterPreset(s.applyBanner);
        s.notice = { tone: 'good', title: t('notice.presetOnPreview', { name: card.name }), lines: [(card.auto.length === 1 ? t('notice.presetOnPreviewLine1') : t('notice.presetOnPreviewLine', { n: card.auto.length }))] };
      });
      return;
    }
    if (!s0.presets?.canApply) return;
    update((s) => { s.busy = 'preset'; s.notice = null; });
    backend
      .applyPreset(id)
      .then(async (r) => {
        const ok = r.problems.length === 0;
        update((s) => {
          s.busy = null;
          s.notice = {
            tone: ok ? 'good' : 'bad',
            title: t(ok ? 'notice.presetOn' : r.applied.length > 0 ? 'notice.presetPartly' : 'notice.presetNotApplied', { name: card.name }),
            lines: [...r.problems, ...r.notes],
          };
          // The old settings are saved now, so Undo preset shows even if the
          // check below doesn't finish.
          if (r.applied.length > 0 && s.presets) s.presets.hasBackup = true;
          if (r.applied.length > 0) s.applyBanner = bannerAfterPreset(s.applyBanner);
        });
        // Your pick: a running game's profile leaves it on when the game closes.
        if (r.applied.length > 0) gpuChangedByHand();
        // Driver settings, not fixes: Results counts fixes only.
        await realScan(t('notice.presetNote', { name: card.name }), 0, true);
      })
      .catch(async (e) => {
        update((s) => {
          s.busy = null;
          // The error can come after some settings changed (saving the
          // backup), so the check below shows what the PC has now.
          s.notice = { tone: 'bad', title: t('notice.presetMaybePartly', { name: card.name }), lines: [errorText(e)] };
        });
        await realScan(t('notice.presetNote', { name: card.name }), 0, true);
      });
  },

  /** Puts back the GPU settings and refresh rate from before any preset. */
  undoPreset() {
    const s0 = getState();
    if (isBusy(s0)) return;
    if (!s0.real) {
      update((s) => {
        if (s.presets) delete s.presets.applied;
        s.applyBanner = withoutPreset(s.applyBanner);
        // Only the rows a preset manages go back. A hand change to another
        // row keeps its value and its own Put back.
        for (const r of s.driver.panel?.rows ?? []) {
          const old = sampleOriginals.get(r.key);
          if (!r.presetManaged || !old) continue;
          r.now = old.now;
          r.nowText = old.nowText;
          r.changed = false;
          sampleOriginals.delete(r.key);
        }
        s.notice = { tone: 'good', title: t('notice.presetUndonePreview'), lines: [t('notice.inTheAppThis3')] };
      });
      return;
    }
    update((s) => { s.busy = 'undoPreset'; s.notice = null; });
    backend
      .undoPreset()
      .then(async (r) => {
        update((s) => {
          s.busy = null;
          s.applyBanner = withoutPreset(s.applyBanner);
          const notes = r.notes ?? [];
          if (r.nothingToUndo) {
            s.notice = { tone: 'good', title: t('notice.nothingToUndo'), lines: notes.length ? notes : [t('notice.frameforgeHasntChangedAny2')] };
          } else if (r.left.length === 0) {
            s.notice = { tone: 'good', title: t('notice.graphicsSettingsAreBack'), lines: [t('notice.restartAnyOpenGame'), ...notes] };
          } else {
            s.notice = { tone: 'bad', title: t('notice.someGraphicsSettingsStill'), lines: [t('notice.theyStayInThe'), ...r.left, ...notes] };
          }
        });
        if (!r.nothingToUndo) {
          gpuChangedByHand();
          await realScan(t('notice.undoPreset'), 0, true);
        }
      })
      .catch(async (e) => {
        update((s) => {
          s.busy = null;
          // The error can come after some settings went back, so the check
          // below shows what the PC has now.
          s.notice = errorNotice(t('notice.undoMayHavePut'), e);
        });
        await realScan(t('notice.undoPreset'), 0, true);
      });
  },

  /** Asks GitHub for a newer version. "auto" is the once-a-day check at
   *  start: it only shows the Home banner when there is one, and says
   *  nothing when it fails. Check now ("manual") says how it went. Only
   *  reads: nothing downloads until Update now. */
  checkUpdates(arg) {
    const auto = arg === 'auto';
    const s0 = getState();
    if (s0.update.phase === 'checking' || s0.update.phase === 'installing') return;
    if (auto) {
      update((s) => { s.settings.lastUpdateCheck = new Date().toISOString(); });
      saveSettings();
    }
    update((s) => { s.update.phase = 'checking'; s.update.error = ''; });
    if (!s0.real) {
      window.setTimeout(() => update((s) => {
        s.update = { phase: 'available', offer: sampleOffer(), error: '', progress: null, checkedAt: new Date().toISOString(), dismissed: false };
      }), 600);
      return;
    }
    backend
      .checkForUpdate()
      .then((raw) => {
        const r = readCheck(raw);
        update((s) => {
          const at = new Date().toISOString();
          if (!r) {
            s.update = { ...s.update, phase: auto ? 'idle' : 'error', error: t('updates.badAnswer'), checkedAt: at };
          } else if (!r.configured) {
            s.update = { ...s.update, phase: 'notSetUp', offer: null, error: '', checkedAt: at };
          } else if (r.available) {
            // A new offer shows its banner again, even after Later.
            const again = s.update.offer?.version !== r.available.version;
            s.update = { phase: 'available', offer: r.available, error: '', progress: null, checkedAt: at, dismissed: again ? false : s.update.dismissed };
          } else {
            s.update = { phase: 'none', offer: null, error: '', progress: null, checkedAt: at, dismissed: false };
          }
        });
      })
      .catch((e) => update((s) => {
        // The automatic check stays quiet: a PC that's offline isn't news.
        s.update = { ...s.update, phase: auto ? 'idle' : 'error', error: auto ? '' : errorText(e) };
      }));
  },

  /** Update now: downloads the version Check now found, checks its
   *  signature and runs its installer, which closes TweakHawk and opens the
   *  new version. Not while something else runs or Game mode is on. */
  installUpdate() {
    const s0 = getState();
    const offer = s0.update.offer;
    if (!offer || s0.update.phase !== 'available' || !s0.real || isBusy(s0)) return;
    if (s0.gameMode) {
      update((s) => { s.notice = { tone: 'bad', title: t('updates.notNow'), lines: [t('updates.gameModeFirst')] }; });
      return;
    }
    update((s) => { s.busy = 'update'; s.update.phase = 'installing'; s.update.progress = null; s.update.error = ''; });
    backend
      .installUpdate(offer.version)
      // On success the installer closes TweakHawk, so this rarely runs.
      .then(() => update((s) => { s.busy = null; s.notice = { tone: 'good', title: t('updates.installing'), lines: [t('updates.installingSub')] }; }))
      .catch((e) => update((s) => {
        s.busy = null;
        s.update.phase = 'available';
        s.update.progress = null;
        s.notice = errorNotice(t('updates.failed'), e);
      }));
  },

  /** Later on the Home banner: hides it until the next start or a newer offer. */
  dismissUpdate() {
    update((s) => { s.update.dismissed = true; });
  },

  /** "See what's new": Settings > Updates, where the changes are listed. */
  openWhatsNew() {
    actions.dismissUpdated('');
    update((s) => { s.route = 'settings'; s.settingsArea = 'updates'; });
  },

  /** "See the update" on Home: Settings > Updates, with Update now. */
  showUpdates() {
    update((s) => { s.route = 'settings'; s.settingsArea = 'updates'; });
  },

  /** Closes "Updated to …" for good: this version's news has been seen. */
  dismissUpdated() {
    update((s) => { s.updatedTo = ''; s.settings.seenVersion = APP_VERSION; });
    saveSettings();
  },

  setSettingsArea(arg) {
    const areas = ['general', 'safety', 'history', 'gameMode', 'display', 'updates', 'sample', 'pc'] as const;
    const area = areas.find((a) => a === arg);
    if (!area) return;
    update((s) => { s.settingsArea = area; });
    if (area === 'history') actions.loadChanges('');
    if (area === 'pc') {
      actions.loadBattery('');
      actions.loadWake('');
      actions.loadStorageSense('');
    }
  },

  /** This PC's Battery health card, read again each time This PC opens
   *  (only reads). The preview shows the sample PC's card instead. */
  loadBattery() {
    if (!getState().real) return;
    backend
      .batteryInfo()
      .then((card) => update((s) => { s.battery = card; s.batteryError = ''; }))
      .catch((e) => update((s) => { s.batteryError = errorText(e); }));
  },

  /** This PC's Wake-cause explainer card, read when This PC opens or when
   *  Read again is clicked (only reads). */
  loadWake() {
    if (!getState().real) return;
    backend
      .wakeInfo()
      .then((card) => update((s) => { s.wake = card; s.wakeError = ''; }))
      .catch((e) => update((s) => { s.wakeError = errorText(e); }));
  },

  /** This PC's Storage Sense status card, read when This PC opens. Strictly read-only. */
  loadStorageSense() {
    if (!getState().real) return;
    backend
      .storageSenseInfo()
      .then((card) => update((s) => { s.storageSense = card; s.storageSenseError = ''; }))
      .catch((e) => update((s) => { s.storageSenseError = errorText(e); }));
  },

  /** A sidebar tab for a part of Settings (History, This PC): opens Settings
   *  at that part. Only reads, like any other tab. */
  openSettingsArea(arg) {
    if (arg !== 'history' && arg !== 'pc') return;
    actions.go('settings');
    actions.setSettingsArea(arg);
  },

  /** Settings > History: reads history.json through the Rust side (only
   *  reads). The preview shows sample lines. */
  loadChanges() {
    const s0 = getState();
    if (!s0.real) {
      if (s0.changes === null) update((s) => { s.changes = structuredClone(sampleChanges); s.changesError = ''; });
      return;
    }
    backend
      .changeHistory()
      .then((rows) => update((s) => { s.changes = rows; s.changesError = ''; }))
      .catch((e) => update((s) => { s.changes ??= []; s.changesError = errorText(e); }));
  },

  /** Put back on one History line ("kind:key"). It never reads the line to
   *  decide what to write: it starts the same verified Undo as the rest of
   *  the app (Keep or Revert's revert for a fix, Undo preset, the driver
   *  panel's Put back), which writes only the original saved in the backup
   *  and reads it back from Windows. Only the line the Rust side offers it on. */
  putBackChange(arg) {
    const s0 = getState();
    const [kind = '', key = ''] = arg.split(':');
    const row = s0.changes?.find((r) => r.kind === kind && r.key === key && r.canPutBack);
    if (!row || key === 'all' || !/^[a-z0-9-]{1,40}$/.test(key) || isBusy(s0)) return;
    if (!s0.real) {
      update((s) => {
        const r = s.changes?.find((x) => x.kind === kind && x.key === key);
        if (!r || !s.changes) return;
        r.canPutBack = false;
        s.changes.unshift({ ...r, at: new Date().toISOString().slice(0, 19) + 'Z', before: r.after, after: r.before, status: 'put-back', source: 'app', canPutBack: false });
        s.notice = { tone: 'good', title: t('notice.putBackPreview', { name: r.name }), lines: [t('notice.putBackPreviewLine')] };
      });
      return;
    }
    if (kind === 'preset') {
      actions.undoPreset('');
      return;
    }
    if (kind === 'driver') {
      update((s) => { s.busy = 'driver'; s.notice = null; });
      const f = panelFacts();
      backend
        .driverPutBack(key, f.laptop, f.lowEnd)
        .then(async (r) => {
          const ok = r.problems.length === 0;
          update((s) => {
            s.busy = null;
            s.notice = { tone: ok ? 'good' : 'bad', title: t(ok ? 'notice.driverBack' : 'notice.driverNotBack', { name: row.name }), lines: [...r.problems, ...r.notes] };
          });
          if (r.applied.length > 0) {
            gpuChangedByHand();
            await realScan(t('history.scanNote', { name: row.name }), 0, true);
          } else {
            reloadChangesIfLoaded();
          }
        })
        .catch(async (e) => {
          update((s) => {
            s.busy = null;
            s.notice = { tone: 'bad', title: t('notice.driverMayNotBeBack', { name: row.name }), lines: [errorText(e)] };
          });
          await realScan(t('history.scanNote', { name: row.name }), 0, true);
        });
      return;
    }
    // A fix: the same revert as Keep or Revert and the banner's Undo.
    update((s) => { s.busy = 'revert'; s.notice = null; });
    backend
      .revertChanges([key], false)
      .then(async (r) => {
        const notes = r.notes ?? [];
        update((s) => {
          s.busy = null;
          delete s.fixResults[key];
          // The banner shouldn't offer to undo it a second time.
          if (s.applyBanner) {
            const fixes = s.applyBanner.fixes.filter((id) => id !== key);
            // Only "cleaned up" left: nothing to undo, so no banner.
            s.applyBanner = fixes.length > 0 || s.applyBanner.preset ? { ...s.applyBanner, fixes } : null;
          }
          if (r.nothingToUndo) {
            s.notice = revertNothingNotice(notes);
          } else if (r.left.length === 0) {
            s.notice = { tone: 'good', title: t('notice.putBackDone', { name: row.name }), lines: [t('notice.revertDoneLine', { list: row.name }), ...notes] };
          } else {
            s.notice = undoLeftNotice(r, notes);
          }
        });
        saveFixResults();
        if (!r.nothingToUndo) await realScan(t('history.scanNote', { name: row.name }), 0, true);
        else reloadChangesIfLoaded();
      })
      .catch(async (e) => {
        update((s) => {
          s.busy = null;
          // Some settings may have gone back before the error, so the check
          // below shows what the PC has now.
          s.notice = errorNotice(t('notice.revertDidntRun'), e);
        });
        await realScan(t('history.scanNote', { name: row.name }), 0, true);
      });
  },

  /** Settings > Safety > Export recovery kit: a folder in Documents with a
   *  checked copy of the backup, the script and a fixed Undo file. Changes
   *  nothing in Windows. */
  exportRecovery() {
    const s0 = getState();
    if (isBusy(s0)) return;
    if (!s0.real) {
      update((s) => { s.notice = { tone: 'good', title: t('notice.recoveryPreview'), lines: [t('notice.recoveryPreviewLine')] }; });
      return;
    }
    update((s) => { s.busy = 'recovery'; s.notice = null; });
    backend
      .exportRecovery()
      .then((r) => update((s) => {
        s.busy = null;
        const lines = [t('notice.recoveryWhere', { folder: r.folder }), r.kept === 1 ? t('notice.recoveryKeptOne') : t('notice.recoveryKept', { n: r.kept })];
        if (r.skipped > 0) lines.push(r.skipped === 1 ? t('notice.recoverySkippedOne') : t('notice.recoverySkipped', { n: r.skipped }));
        if (r.gpuSaved) lines.push(t('notice.recoveryGpu'));
        s.notice = { tone: 'good', title: t('notice.recoveryMade'), lines };
      }))
      .catch((e) => update((s) => {
        s.busy = null;
        s.notice = errorNotice(t('notice.recoveryFailed'), e);
      }));
  },

  /** Ignore or stop ignoring one check. Saved on this PC only, and undone
   *  with the same button, so nothing on Windows changes. */
  toggleIgnoreCheck(arg) {
    if (!arg || !getState().scan.found.some((c) => c.area === arg)) return;
    update((s) => {
      const list = s.settings.ignoredChecks;
      const ignored = !list.includes(arg);
      s.settings.ignoredChecks = ignored ? [...list, arg].slice(-60) : list.filter((a) => a !== arg);
      s.ignoreNews = { area: arg, ignored };
    });
    saveSettings();
  },

  toggleAllChecks() {
    update((s) => { s.showAllChecks = !s.showAllChecks; });
  },

  /** Home's More details: shows or hides the extras under the main list. */
  toggleHomeMore() {
    update((s) => { s.showHomeMore = !s.showHomeMore; });
  },
  toggleAllProblems() {
    update((s) => { s.showAllProblems = !s.showAllProblems; });
  },

  /** Undo everything (sidebar) and Undo all (History, Settings) ask first in
   *  a notice, since one stray click would put back every change. Its button
   *  runs Undo all. In preview it only says what would happen. */
  askUndoAll() {
    const s0 = getState();
    if (isBusy(s0)) return;
    update((s) => {
      s.notice = s.real
        ? { tone: 'bad', title: t('notice.undoAllAsk'), lines: [t('notice.undoAllAskLine')], undo: { label: t('notice.undoAllGo'), action: 'undoAll' } }
        : { tone: 'good', title: t('notice.undoAllAsk'), lines: [t('settings.undo.preview')] };
    });
  },

  pickGame(arg) {
    update((s) => {
      const i = Number(arg);
      if (Number.isInteger(i) && i >= 0 && i < s.games.length) s.bench.game = i;
    });
  },

  runBench() {
    // Still sample data: real fps capture (for example with Intel's PresentMon tool) comes later.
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
    if (key === 'startWithWindows') {
      const s0 = getState();
      if (s0.real && s0.startupUnread) {
        refreshStartup();
        return;
      }
      const on = s0.real ? s0.startup?.on === true : s0.settings.startWithWindows;
      if (on) actions.setStartup('off');
      // Turning it on changes Windows' startup list, so it asks first.
      else update((s) => { s.startupAsk = true; });
      return;
    }
    update((s) => {
      const k = key as keyof Settings;
      if (typeof s.settings[k] === 'boolean') (s.settings as unknown as Record<string, boolean>)[k] = !s.settings[k];
    });
    saveSettings();
    if (key === 'closeToTray' && getState().real) {
      const want = getState().settings.closeToTray;
      // If Windows' side didn't take it, the switch goes back to what's true.
      void backend.setCloseToTray(want).catch((e) => {
        update((s) => {
          s.settings.closeToTray = !want;
          s.notice = errorNotice(t('notice.closeToTrayFailed'), e);
        });
        saveSettings();
      });
    }
    if (key === 'gameStrip' && getState().real) {
      const { gameStrip: want, gameStripCorner: corner } = getState().settings;
      // The strip window didn't open (or close): the switch shows what's true.
      // Only for the newest click: a later one already decided the strip
      // (the Rust side runs them in order), so an old failure must not undo it.
      const call = ++stripCalls;
      void backend.setGameStrip(want, corner).catch((e) => {
        if (call !== stripCalls) return;
        update((s) => {
          s.settings.gameStrip = !want;
          s.notice = errorNotice(t('notice.gameStripFailed'), e);
        });
        saveSettings();
      });
    }
  },

  /** Moves the game strip to another corner (`arg` is the corner name). */
  setStripCorner(corner) {
    if (!isStripCorner(corner)) return;
    const before = getState().settings.gameStripCorner;
    update((s) => { s.settings.gameStripCorner = corner; });
    saveSettings();
    const s0 = getState();
    if (!s0.real || !s0.settings.gameStrip) return;
    const call = ++stripCalls;
    void backend.setGameStrip(true, corner).catch((e) => {
      if (call !== stripCalls) return;
      update((s) => {
        s.settings.gameStripCorner = before;
        s.notice = errorNotice(t('notice.gameStripFailed'), e);
      });
      saveSettings();
    });
  },

  cancelStartup() {
    update((s) => { s.startupAsk = false; });
  },

  /** "Start with Windows". 'on' only after the person pressed Turn on in the ask. */
  setStartup(arg) {
    if (arg !== 'on' && arg !== 'off') return;
    const on = arg === 'on';
    const s0 = getState();
    if (!s0.real) {
      update((s) => {
        s.startupAsk = false;
        s.settings.startWithWindows = on;
        s.notice = { tone: 'good', title: on ? t('notice.frameforgeStartsWithWindows') : t('notice.frameforgeWontStartWith'), lines: [t('notice.inThisPreviewNothing')] };
      });
      saveSettings();
      return;
    }
    if (isBusy(s0)) return;
    update((s) => { s.busy = 'startup'; s.startupAsk = false; s.notice = null; });
    backend
      .setStartWithWindows(on)
      .then((st) => update((s) => {
        s.busy = null;
        s.startup = st;
        const lines = on
          ? [t('notice.itStartsInThe')]
          : [t('notice.itWasTakenOff')];
        if (on && st.offInTaskManager) lines.push(t('notice.taskManagersStartupTab'));
        s.notice = { tone: 'good', title: on ? t('notice.frameforgeStartsWithWindows') : t('notice.frameforgeWontStartWith'), lines };
      }))
      .catch((e) => {
        update((s) => {
          s.busy = null;
          s.notice = { tone: 'bad', title: on ? t('notice.frameforgeWasntAddedTo') : t('notice.frameforgeWasntTakenOff'), lines: [errorText(e)] };
        });
        refreshStartup();
      });
  },

  /** Shared profiles: puts your profiles on the clipboard as text. */
  copyShare() {
    const s0 = getState();
    if (s0.settings.profiles.length === 0) return;
    const text = exportProfiles(s0.settings.profiles);
    const n = s0.settings.profiles.length;
    const done = (): void => update((s) => {
      s.share.text = '';
      s.notice = { tone: 'good', title: n === 1 ? t('notice.profilesCopied1') : t('notice.profilesCopiedN', { n }), lines: [t('notice.pasteTheTextTo')] };
    });
    const failed = (): void => update((s) => { s.share.text = text; });
    if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).then(done, failed);
    else failed();
  },

  /** Opens or closes the paste box for shared profiles. */
  toggleSharePaste() {
    update((s) => {
      s.share.open = !s.share.open;
      s.share.preview = null;
      if (!s.share.open) s.drafts.sharePaste = '';
    });
  },

  /** Reads the pasted text and shows what it would add. Adds nothing. */
  previewShare() {
    const r = readSharedProfiles(getState().drafts.sharePaste);
    update((s) => {
      if ('error' in r) {
        s.share.preview = null;
        s.notice = { tone: 'bad', title: t('notice.thoseProfilesCouldntBe'), lines: [r.error] };
      } else if (r.profiles.length === 0) {
        s.share.preview = null;
        s.notice = { tone: 'bad', title: t('notice.noProfilesToAdd'), lines: r.skipped.length ? r.skipped : [t('notice.thePasteHasNo')] };
      } else {
        s.share.preview = r;
        s.notice = null;
      }
    });
  },

  /** Adds the previewed profiles, after the person pressed Add. */
  addShared() {
    const s0 = getState();
    const preview = s0.share.preview;
    if (!preview) return;
    const merged = mergeProfiles(s0.settings.profiles, preview.profiles);
    if (!merged) {
      update((s) => { s.notice = { tone: 'bad', title: t('notice.thatMakesTooMany'), lines: [t('notice.frameforgeKeepsUpTo2')] }; });
      return;
    }
    const n = preview.profiles.length;
    update((s) => {
      s.settings.profiles = merged;
      s.share = { text: '', open: false, preview: null };
      s.drafts.sharePaste = '';
      s.notice = { tone: 'good', title: n === 1 ? t('notice.profilesAdded1') : t('notice.profilesAddedN', { n }), lines: [s.real ? t('notice.theyTurnOnWhen') : t('notice.inThisPreviewNo')] };
    });
    saveSettings();
  },

  setLanguage(code) {
    if (!languages.some((l) => l.code === code)) return;
    update((s) => { s.settings.language = code; });
    saveSettings();
  },

  setTempUnit(arg) {
    if (arg === 'C' || arg === 'F') {
      update((s) => { s.settings.tempUnit = arg; });
      saveSettings();
    }
  },
};
