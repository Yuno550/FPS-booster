// Read-only actions for the Crash explainer section on System Status.
import { backend, errorText } from './backend.js';
import { getState, update } from './store.js';
import { sampleCrashes } from './views/crashes.js';

/** Reads recent Windows crash / WER events via the Rust backend (strictly read-only). */
export function loadCrashes(): void {
  const s0 = getState();
  if (!s0.real) {
    update((s) => { s.status.crashes = sampleCrashes(); s.status.crashesError = ''; });
    return;
  }
  backend
    .recentCrashes()
    .then((report) => update((s) => {
      s.status.crashes = report;
      s.status.crashesError = report.logError ?? '';
    }))
    .catch((e) => update((s) => {
      s.status.crashes = { windowDays: 14, totalEvents: 0, crashes: [], logError: errorText(e) };
      s.status.crashesError = errorText(e);
    }));
}

export const crashActions: Record<string, (arg: string) => void> = {
  refreshCrashes() {
    loadCrashes();
  },
};
