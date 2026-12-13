// What the Storage Map, System Status and the old installers list do on a
// click. actions.ts adds these to its list. Real app: the Rust side through
// backend.ts. Preview: the samples in sampleStorage.ts.
//
// Everything here only reads, except Move to Recycle Bin, which moves the
// old installers you ticked to the Recycle Bin (never deletes them).
import { backend, errorText } from './backend.js';
import { isBusy } from './busy.js';
import { sizeWords } from './format.js';
import { t } from './i18n/index.js';
import { LIVE_POINTS } from './mock.js';
import { SAMPLE_CLOSER, sampleDrive, sampleDrives, sampleInstallers, sampleProcesses, sampleSsd, sampleVitals } from './sampleStorage.js';
import { getState, update } from './store.js';
import { flatten, MAP_H, MAP_W, SampleNode, sampleView } from './treemap.js';
import type { ProcessSort } from './types.js';

/** How often a running scan is asked how far it got. */
export const SCAN_POLL_MS = 600;
/** The program list reads every this many live ticks (seconds). */
export const PROCESS_EVERY = 2;

/** The preview's drive, kept so Look closer can add to it. */
let previewTree: SampleNode | null = null;
let scanTimer: number | undefined;

function previewRoot(drive: string): SampleNode {
  if (!previewTree || previewTree.name !== drive) {
    previewTree = sampleDrive();
    previewTree.name = drive;
  }
  return previewTree;
}

/** Asks the running scan how far it got, until it ends, then shows the map. */
function pollScan(): void {
  window.clearTimeout(scanTimer);
  scanTimer = window.setTimeout(() => {
    backend
      .storageStatus()
      .then((p) => {
        update((s) => { s.storage.progress = p; });
        if (p.running) {
          pollScan();
          return;
        }
        if (p.done && !p.error) storageActions.storageGo('0');
      })
      .catch((e) => update((s) => { s.storage.error = errorText(e); s.storage.progress = null; }));
  }, SCAN_POLL_MS);
}

/** Reads the drives and SSD health once, for the drive list's badges. */
export function loadStorageDrives(): void {
  const s0 = getState();
  if (!s0.real) {
    update((s) => { s.storage.drives = sampleDrives(); s.storage.drive ||= 'C:'; });
    return;
  }
  backend
    .storageDrives()
    .then((drives) => update((s) => {
      s.storage.drives = drives;
      if (!drives.some((d) => d.drive === s.storage.drive)) s.storage.drive = drives.find((d) => d.system)?.drive ?? drives[0]?.drive ?? '';
    }))
    .catch((e) => update((s) => { s.storage.error = errorText(e); }));
  // A scan started before the window was reopened is still running: pick it up.
  backend
    .storageStatus()
    .then((p) => {
      if (!p.drive) return;
      update((s) => { s.storage.progress = p; s.storage.drive = p.drive; });
      if (p.running) pollScan();
      else if (p.done && !getState().storage.view) storageActions.storageGo('0');
    })
    .catch(() => { /* no scan yet */ });
}

/** SSD health, read once per visit (Windows only shares it with administrator rights). */
export function loadSsd(): void {
  const s0 = getState();
  if (!s0.real) {
    update((s) => { s.status.ssd = sampleSsd(); s.status.ssdError = ''; });
    return;
  }
  backend
    .ssdHealth()
    .then((list) => update((s) => { s.status.ssd = list; s.status.ssdError = ''; }))
    .catch((e) => update((s) => { s.status.ssd = []; s.status.ssdError = errorText(e); }));
}

let statusInFlight = false;
let statusTick = 0;

function pushRate(series: number[], v: number | null): void {
  if (typeof v !== 'number') return;
  series.push(v);
  if (series.length > LIVE_POINTS) series.shift();
}

/** One System Status reading: network and drives each second, programs
 *  every 2 seconds. main.ts calls it from the live loop, which already
 *  skips quiet and hidden. `done` swaps the numbers on the page. */
export function readStatus(done: () => void): void {
  statusTick += 1;
  const s = getState();
  const withProcs = statusTick % PROCESS_EVERY === 1;
  if (!s.real) {
    s.status.vitals = sampleVitals(statusTick);
    pushRate(s.status.netUp, s.status.vitals.netUp);
    pushRate(s.status.netDown, s.status.vitals.netDown);
    if (withProcs) s.status.processes = sampleProcesses(statusTick, s.status.sort);
    done();
    return;
  }
  if (statusInFlight) return;
  statusInFlight = true;
  const vitals = backend.systemVitals().then((v) => {
    s.status.vitals = v;
    pushRate(s.status.netUp, v.netUp);
    pushRate(s.status.netDown, v.netDown);
  });
  const procs = withProcs ? backend.topProcesses(s.status.sort).then((rows) => { s.status.processes = rows; }) : Promise.resolve();
  void Promise.allSettled([vitals, procs]).then(() => {
    statusInFlight = false;
    if (getState().route === 'status') done();
  });
}

/** Old installers in Downloads. Only reads. */
export function loadInstallers(): void {
  const s0 = getState();
  if (s0.sweep.phase === 'running') return;
  if (!s0.real) {
    update((s) => { s.sweep.phase = 'done'; if (s.sweep.list.length === 0 && !s.sweep.note) s.sweep.list = sampleInstallers(); });
    return;
  }
  update((s) => { s.sweep.phase = 'running'; s.sweep.error = ''; });
  backend
    .oldInstallers()
    .then((list) => update((s) => {
      s.sweep.list = list;
      s.sweep.phase = 'done';
      // Only names still on the list stay ticked.
      s.sweep.picked = s.sweep.picked.filter((n) => list.some((x) => x.name === n));
    }))
    .catch((e) => update((s) => { s.sweep.phase = 'done'; s.sweep.error = errorText(e); }));
}

export const storageActions: Record<string, (arg: string) => void> = {
  pickStorageDrive(arg) {
    const s0 = getState();
    if (s0.storage.progress?.running || !s0.storage.drives.some((d) => d.drive === arg)) return;
    update((s) => {
      if (s.storage.drive !== arg) s.storage.view = null;
      s.storage.drive = arg;
      s.storage.progress = null;
      s.storage.error = '';
    });
  },

  /** Reads the picked drive. Only reads; it can be stopped. */
  scanStorage() {
    const s0 = getState();
    const drive = s0.storage.drive;
    if (!drive || s0.storage.progress?.running) return;
    if (!s0.real) {
      previewTree = null;
      update((s) => {
        s.storage.view = null;
        s.storage.error = '';
        s.storage.progress = { drive, running: true, done: false, cancelled: false, partial: false, items: 0, seconds: 0, denied: 0, error: null };
      });
      let step = 0;
      const tick = (): void => {
        step += 1;
        const p = getState().storage.progress;
        if (!p?.running) return;
        if (step < 4) {
          update((s) => { if (s.storage.progress) { s.storage.progress.items = step * 41_327; s.storage.progress.seconds = step; } });
          scanTimer = window.setTimeout(tick, 400);
          return;
        }
        update((s) => {
          s.storage.progress = { ...p, running: false, done: true, items: 168_204, seconds: 4, denied: 3 };
          s.storage.view = sampleView(previewRoot(drive), 0);
        });
      };
      scanTimer = window.setTimeout(tick, 400);
      return;
    }
    update((s) => { s.storage.view = null; s.storage.error = ''; });
    backend
      .storageScan(drive)
      .then((p) => {
        update((s) => { s.storage.progress = p; });
        pollScan();
      })
      .catch((e) => update((s) => { s.storage.error = errorText(e); }));
  },

  stopStorage() {
    const s0 = getState();
    if (!s0.storage.progress?.running) return;
    if (!s0.real) {
      window.clearTimeout(scanTimer);
      update((s) => { if (s.storage.progress) s.storage.progress = { ...s.storage.progress, running: false, cancelled: true }; });
      return;
    }
    void backend.storageCancel().catch((e) => update((s) => { s.storage.error = errorText(e); }));
  },

  /** Opens folder `arg` (its number) on the map. */
  storageGo(arg) {
    const id = Number(arg);
    if (!Number.isInteger(id) || id < 0) return;
    const s0 = getState();
    if (!s0.real) {
      const v = sampleView(previewRoot(s0.storage.drive || 'C:'), id);
      if (v) update((s) => { s.storage.view = v; });
      return;
    }
    update((s) => { s.storage.busy = true; });
    backend
      .storageView(id, MAP_W, MAP_H)
      .then((v) => update((s) => { s.storage.view = v; s.storage.error = ''; }))
      .catch((e) => update((s) => { s.storage.error = errorText(e); }))
      .finally(() => update((s) => { s.storage.busy = false; }));
  },

  /** Reads one folder that was past the scan's depth. Only reads. */
  storageCloser() {
    const s0 = getState();
    const v = s0.storage.view;
    if (!v?.needsScan || s0.storage.busy) return;
    if (!s0.real) {
      const node = flatten(previewRoot(s0.storage.drive || 'C:'))[v.id];
      if (node?.unread) {
        node.unread = false;
        node.children = SAMPLE_CLOSER.map((c) => ({ ...c }));
        node.bytes = node.children.reduce((a, c) => a + c.bytes, 0);
      }
      update((s) => { s.storage.view = sampleView(previewRoot(s.storage.drive || 'C:'), v.id); });
      return;
    }
    update((s) => { s.storage.busy = true; });
    backend
      .storageCloser(v.id, MAP_W, MAP_H)
      .then((nv) => update((s) => { s.storage.view = nv; s.storage.error = ''; }))
      .catch((e) => update((s) => { s.storage.error = errorText(e); }))
      .finally(() => update((s) => { s.storage.busy = false; }));
  },

  /** Shows a folder or file in File Explorer. Only a number goes over; the
   *  Rust side checks the path again first. */
  storageOpen(arg) {
    const id = Number(arg);
    if (!Number.isInteger(id) || id < 0) return;
    if (!getState().real) {
      update((s) => { s.notice = { tone: 'good', title: t('storage.openPreview'), lines: [t('notice.inTheAppThis')] }; });
      return;
    }
    void backend.storageOpen(id).catch((e) => update((s) => { s.storage.error = errorText(e); }));
  },

  /** Sorts the program table by memory, CPU or name. */
  sortProcesses(arg) {
    if (arg !== 'ram' && arg !== 'cpu' && arg !== 'name') return;
    const sort = arg as ProcessSort;
    const s0 = getState();
    update((s) => {
      s.status.sort = sort;
      // Sorted here straight away, so the click shows at once.
      s.status.processes = [...s.status.processes].sort((a, b) =>
        sort === 'name' ? a.name.toLowerCase().localeCompare(b.name.toLowerCase()) : sort === 'cpu' ? b.cpu - a.cpu || b.ramMb - a.ramMb : b.ramMb - a.ramMb);
    });
    if (s0.real) void backend.topProcesses(sort).then((rows) => update((s) => { if (s.status.sort === sort) s.status.processes = rows; })).catch(() => { /* keep the list */ });
  },

  refreshSsd() {
    loadSsd();
  },

  /** Opens or closes the Clean up checklist under its hero. */
  toggleCleanup() {
    update((s) => { s.cleanupOpen = !s.cleanupOpen; });
  },

  loadInstallers() {
    loadInstallers();
  },

  /** Ticks or unticks one old installer. None is ticked to begin with. */
  toggleInstaller(arg) {
    const s0 = getState();
    if (s0.sweep.busy || !s0.sweep.list.some((x) => x.name === arg)) return;
    update((s) => {
      s.sweep.picked = s.sweep.picked.includes(arg) ? s.sweep.picked.filter((n) => n !== arg) : [...s.sweep.picked, arg];
      s.sweep.confirm = false;
      s.sweep.note = null;
    });
  },

  /** Asks once before moving the ticked files, naming how many and how big. */
  askRecycleInstallers() {
    const s0 = getState();
    if (s0.sweep.busy || s0.sweep.picked.length === 0 || isBusy(s0)) return;
    update((s) => { s.sweep.confirm = true; s.sweep.note = null; });
  },

  cancelRecycleInstallers() {
    update((s) => { s.sweep.confirm = false; });
  },

  /** Moves the ticked old installers to the Recycle Bin. You can put them
   *  back from there; Windows asks first if one is too big for it. */
  recycleInstallers() {
    const s0 = getState();
    const names = s0.sweep.picked.filter((n) => s0.sweep.list.some((x) => x.name === n));
    if (!s0.sweep.confirm || s0.sweep.busy || names.length === 0 || isBusy(s0)) return;
    if (!s0.real) {
      const bytes = s0.sweep.list.filter((x) => names.includes(x.name)).reduce((a, x) => a + x.bytes, 0);
      update((s) => {
        s.sweep.list = s.sweep.list.filter((x) => !names.includes(x.name));
        s.sweep.picked = [];
        s.sweep.confirm = false;
        s.sweep.note = { tone: 'good', text: `${t('sweep.moved', { n: names.length, size: sizeWords(bytes) })} ${t('notice.inTheAppThis')}` };
      });
      return;
    }
    update((s) => { s.sweep.busy = true; s.sweep.confirm = false; });
    backend
      .recycleInstallers(names)
      .then((r) => update((s) => {
        const moved = r.moved.length;
        const lines = [
          moved > 0 ? t('sweep.moved', { n: moved, size: sizeWords(r.movedBytes) }) : t('sweep.movedNone'),
          r.skipped.length > 0 ? t('sweep.skipped', { list: r.skipped.join(', ') }) : '',
          r.note ?? '',
        ].filter(Boolean);
        s.sweep.note = { tone: moved > 0 && r.skipped.length === 0 ? 'good' : 'bad', text: lines.join(' ') };
        s.sweep.list = s.sweep.list.filter((x) => !r.moved.includes(x.name));
        s.sweep.picked = [];
      }))
      .catch((e) => update((s) => { s.sweep.note = { tone: 'bad', text: errorText(e) }; }))
      .finally(() => {
        update((s) => { s.sweep.busy = false; });
        loadInstallers();
      });
  },

  /** Shows one old installer, or the Downloads folder, in File Explorer. */
  openInstaller(arg) {
    const s0 = getState();
    const name = arg && s0.sweep.list.some((x) => x.name === arg) ? arg : null;
    if (arg && !name) return;
    if (!s0.real) {
      update((s) => { s.notice = { tone: 'good', title: t('sweep.openPreview'), lines: [t('notice.inTheAppThis')] }; });
      return;
    }
    void backend.openInstaller(name).catch((e) => update((s) => { s.sweep.note = { tone: 'bad', text: errorText(e) }; }));
  },
};
