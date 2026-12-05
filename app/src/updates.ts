// Auto-update and "What's new": the small rules the actions and the views
// share. Pure, so the tests can call them without the app.
import { APP_VERSION } from './version.js';
import type { Settings, UpdateCheck, UpdateOffer, UpdateProgress } from './types.js';

/** The automatic check runs at most once in this long. */
export const AUTO_CHECK_EVERY_MS = 20 * 60 * 60 * 1000;
/** How long after start the automatic check waits, so starting stays quick. */
export const AUTO_CHECK_DELAY_MS = 15_000;

/** True when the once-a-day check should run now. */
export function dueForCheck(settings: Settings, now = Date.now()): boolean {
  if (!settings.checkUpdates) return false;
  const last = Date.parse(settings.lastUpdateCheck);
  // No time saved, a broken one or one in the future (a clock that was
  // wrong): check now and save a good time.
  if (!Number.isFinite(last) || last > now) return true;
  return now - last >= AUTO_CHECK_EVERY_MS;
}

/** Takes the Rust side's answer only when it has the right shape. */
export function readCheck(raw: unknown): UpdateCheck | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.configured !== 'boolean' || typeof r.current !== 'string') return null;
  const a = r.available;
  let available: UpdateOffer | null = null;
  if (typeof a === 'object' && a !== null) {
    const o = a as Record<string, unknown>;
    if (typeof o.version !== 'string' || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(o.version) || o.version.length > 40) return null;
    available = {
      version: o.version,
      date: typeof o.date === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(o.date) ? o.date : '',
      notes: typeof o.notes === 'string' ? o.notes.slice(0, 4000) : '',
    };
  }
  return { configured: r.configured, current: r.current, available };
}

/** Takes an "update-progress" event only when it has the right shape. */
export function readProgress(raw: unknown): UpdateProgress | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.downloaded !== 'number' || !Number.isFinite(r.downloaded) || r.downloaded < 0) return null;
  const total = typeof r.total === 'number' && Number.isFinite(r.total) && r.total > 0 ? r.total : null;
  return { downloaded: r.downloaded, total };
}

/** 0 to 100, or null when GitHub didn't say how big the file is. */
export function percent(p: UpdateProgress | null): number | null {
  if (!p || p.total === null) return null;
  return Math.max(0, Math.min(100, Math.round((p.downloaded / p.total) * 100)));
}

/**
 * Release notes as plain lines for the screen. Markdown marks are taken
 * off (headings, bold, list dashes) and empty lines dropped, so the notes
 * read the same as the What's new list. Links never become links.
 */
export function noteLines(notes: string, max = 30): string[] {
  const lines = notes
    .split('\n')
    .map((l) => l
      .replace(/^\s*#{1,6}\s*/, '')
      .replace(/^\s*[-*]\s+/, '• ')
      .replace(/\*\*([^*]+)\*\*/g, '$1')
      .trim())
    .filter((l) => l !== '');
  return lines.length > max ? [...lines.slice(0, max), '…'] : lines;
}

/** What the preview shows after Check now: a made-up next version. */
export function sampleOffer(): UpdateOffer {
  return {
    version: '0.1.0-beta.2',
    date: '',
    notes: '### Bug fixes\n- A sample fix, so you can see how an update looks.\n### Quality of life\n- A sample change that makes something easier.',
  };
}

/**
 * Which version's "what's new" to point at on this start. A first run
 * (nothing saved) points at nothing; it only saves this version. An older
 * saved version means TweakHawk was updated since.
 */
export function updatedSince(seen: string, current = APP_VERSION): string {
  if (seen === '' || seen === current) return '';
  return current;
}
