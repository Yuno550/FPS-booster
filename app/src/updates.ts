// Auto-update and "What's new": the small rules the actions and the views
// share. Pure, so the tests can call them without the app.
import { APP_VERSION } from './version.js';
import type { ChangelogVersion, Settings, UpdateCheck, UpdateOffer, UpdateProgress } from './types.js';

/** The automatic check runs at most once in this long. */
const AUTO_CHECK_EVERY_MS = 20 * 60 * 60 * 1000;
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
  // Going back to an older version (or a saved value that isn't a version)
  // isn't an update, so Home says nothing then.
  return isNewer(seen, current) ? current : '';
}

/**
 * True when this start should play the update splash: TweakHawk was
 * updated since the last start, and the splash hasn't played for this
 * version yet. The caller saves splashVersion before it plays, so a
 * restart (or a crash during the splash) never plays it twice.
 */
export function updateSplashDue(
  settings: Pick<Settings, 'seenVersion' | 'splashVersion'>,
  current = APP_VERSION,
): boolean {
  if (settings.splashVersion === current) return false;
  return updatedSince(settings.seenVersion, current) === current;
}

/** The longest highlight line the splash shows, in characters. */
const HIGHLIGHT_MAX = 110;

/**
 * The top lines of a changelog entry for the update splash. New first,
 * then quality of life, then fixes; known limits never. Items with a bold
 * label ("Tidier updates: ...") come before plain ones, and a plain one
 * (like a "nothing new" note) only shows when there are fewer than two.
 */
export function splashHighlights(entry: ChangelogVersion | undefined, max = 3): string[] {
  if (!entry || max <= 0) return [];
  const order: ChangelogVersion['sections'][number]['kind'][] = ['new', 'qol', 'fixed'];
  const labelled: string[] = [];
  const plain: string[] = [];
  for (const kind of order) {
    for (const section of entry.sections) {
      if (section.kind !== kind) continue;
      for (const group of section.groups) {
        for (const item of group.items) {
          const text = item.map((p) => p.text).join('').replace(/\s+/g, ' ').trim();
          if (text === '') continue;
          (item[0]?.bold ? labelled : plain).push(shorten(text, HIGHLIGHT_MAX));
        }
      }
    }
  }
  // Two labelled lines are enough; a plain line only fills a short list.
  if (labelled.length >= Math.min(2, max)) return labelled.slice(0, max);
  return [...labelled, ...plain].slice(0, max);
}

/** Cuts a line at a word before `max` characters and adds an ellipsis. */
function shorten(text: string, max: number): string {
  if (text.length <= max) return text;
  const cut = text.slice(0, max - 1);
  const space = cut.lastIndexOf(' ');
  return `${(space > max / 2 ? cut.slice(0, space) : cut).replace(/[\s,;:.]+$/, '')}…`;
}

/** "1.2.3" or "1.2.3-beta.4" split into parts, or null when it isn't one. */
function parseVersion(v: string): { core: number[]; pre: string[] } | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*))?$/.exec(v.trim());
  if (!m) return null;
  return { core: [Number(m[1]), Number(m[2]), Number(m[3])], pre: m[4] ? m[4].split('.') : [] };
}

/** True when `to` is a later version than `from`, the same order the Rust
 *  side uses (a beta comes before its release, beta.10 after beta.2). */
export function isNewer(from: string, to: string): boolean {
  const a = parseVersion(from);
  const b = parseVersion(to);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) {
    if (a.core[i] !== b.core[i]) return (b.core[i] ?? 0) > (a.core[i] ?? 0);
  }
  if (a.pre.length === 0 || b.pre.length === 0) return a.pre.length > 0 && b.pre.length === 0;
  for (let i = 0; i < Math.max(a.pre.length, b.pre.length); i++) {
    const x = a.pre[i];
    const y = b.pre[i];
    if (x === undefined) return true;
    if (y === undefined) return false;
    if (x === y) continue;
    const xn = /^\d+$/.test(x);
    const yn = /^\d+$/.test(y);
    if (xn && yn) return Number(y) > Number(x);
    if (xn !== yn) return xn;
    return y > x;
  }
  return false;
}
