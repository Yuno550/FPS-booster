// System Status: how the PC is doing right now, as cards with a line of the
// last minute each, and the programs using the most. Only reads.
//
// CPU, graphics card and memory come from the same once-a-second reading as
// Home (main.ts). Network, cores and drive space come from system_vitals,
// the program list from top_processes every 2 seconds, and both only while
// this tab shows. Everything stops while a game with a profile runs or the
// window is hidden (quiet.ts), and the page then says so.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon, IconName } from '../icons.js';
import { sparkline, Tone } from '../components/charts.js';
import { scoreLabel, shownScore, sizeWords, temp } from '../format.js';
import { isQuiet } from '../quiet.js';
import { ssdBadge } from './storage.js';
import { crashesSection } from './crashes.js';
import { applyWidths, html, SafeHtml } from '../ui.js';
import type { AppState, DriveSpace, ProcessRow, ProcessSort, ProcessTag } from '../types.js';

export const TAG_TEXT: Record<ProcessTag, TextKey> = {
  windows: 'status.tag.windows',
  overlay: 'status.tag.overlay',
  background: 'status.tag.background',
  preinstalled: 'status.tag.preinstalled',
};

const TAG_TONE: Record<ProcessTag, string> = {
  windows: 'neutral',
  overlay: 'attention',
  background: 'attention',
  preinstalled: 'bad',
};

const SORTS: { id: ProcessSort; label: TextKey }[] = [
  { id: 'name', label: 'status.col.name' },
  { id: 'ram', label: 'status.col.ram' },
  { id: 'cpu', label: 'status.col.cpu' },
];

const last = (a: number[]): number | undefined => a[a.length - 1];

/** 2.4 MB/s, 180 KB/s. */
export function rateWords(bytesPerSec: number | null | undefined): string {
  if (typeof bytesPerSec !== 'number' || !Number.isFinite(bytesPerSec)) return '–';
  const kb = bytesPerSec / 1024;
  if (kb >= 1024) return t('status.mbps', { n: (kb / 1024).toFixed(1) });
  return t('status.kbps', { n: Math.round(kb) });
}

interface Card {
  key: string;
  title: TextKey;
  icon: IconName;
  value: string;
  unit?: string;
  sub?: SafeHtml | string;
  series?: number[];
  min?: number;
  max?: number;
  tone?: Tone;
  bar?: number;
  wide?: boolean;
  body?: SafeHtml;
}

function card(c: Card): SafeHtml {
  return html`
    <section class="card vital ${c.wide ? 'vital-wide' : ''}" aria-labelledby="vital-${c.key}">
      <div class="card-top">
        <h2 class="card-title" id="vital-${c.key}">${icon(c.icon)}${t(c.title)}</h2>
      </div>
      <p class="card-value">${c.value}${c.unit ? html`<span class="card-unit${c.unit === '%' ? ' card-unit-tight' : ''}">${c.unit}</span>` : ''}</p>
      ${c.sub ? html`<p class="card-sub">${c.sub}</p>` : ''}
      ${typeof c.bar === 'number' ? html`<span class="bar" aria-hidden="true"><span class="bar-fill" data-w="${Math.max(0, Math.min(100, Math.round(c.bar)))}"></span></span>` : ''}
      ${c.body ?? ''}
      ${c.series && c.series.length > 1 ? sparkline(c.series, c.min ?? 0, c.max ?? 100, c.tone ?? 'blue', `spark-${c.key}`) : ''}
    </section>`;
}

function driveLine(s: AppState, d: DriveSpace): SafeHtml {
  const used = d.sizeBytes > 0 ? ((d.sizeBytes - d.freeBytes) / d.sizeBytes) * 100 : 0;
  return html`
    <li class="vital-drive">
      <span class="vital-drive-name"><b>${d.drive}</b>${ssdBadge(s.status.ssd, d.drive)}</span>
      <span class="bar" aria-hidden="true"><span class="bar-fill ${used >= 90 ? 'tone-orange' : ''}" data-w="${Math.round(used)}"></span></span>
      <span class="card-sub">${t('storage.drive.free', { free: sizeWords(d.freeBytes), size: sizeWords(d.sizeBytes) })}</span>
    </li>`;
}

/** The six cards. Redrawn in place each second (tickStatusPage). */
export function statusCards(s: AppState): SafeHtml {
  const { live, settings } = s;
  const v = s.status.vitals;
  const checked = s.scan.phase === 'done' || s.lastScan.date !== '';
  const score = checked ? shownScore(s) : null;
  const ssdWarn = (s.status.ssd ?? []).filter((d) => d.status === 'warn' || d.status === 'bad');
  const cpu = last(live.cpu);
  const gpu = last(live.gpu);
  const ram = last(live.ramUsed);
  const ramPct = typeof ram === 'number' && live.ramTotal > 0 ? (ram / live.ramTotal) * 100 : undefined;
  const cpuTemp = last(live.cpuTemp);
  const gpuTemp = last(live.gpuTemp);
  const drives = v?.drives.filter((d) => d.system || d.games) ?? [];
  const cards: Card[] = [
    {
      key: 'health',
      title: 'status.health',
      icon: 'shield',
      value: score === null ? '–' : String(score),
      unit: score === null ? '' : t('status.outOf'),
      sub: html`${score === null ? t('status.health.none') : scoreLabel(score)}${ssdWarn.length > 0 ? html` · <span class="text-orange">${t('status.health.ssd', { n: ssdWarn.length })}</span>` : ''}`,
    },
    {
      key: 'cpu',
      title: 'status.cpu',
      icon: 'cpu',
      value: typeof cpu === 'number' ? String(Math.round(cpu)) : '–',
      unit: '%',
      sub: [v?.cores ? t('status.cores', { n: v.cores }) : '', typeof cpuTemp === 'number' ? temp(cpuTemp, settings.tempUnit) : t('status.cpuTempNone')].filter(Boolean).join(' · '),
      series: live.cpu,
    },
    {
      key: 'gpu',
      title: 'status.gpu',
      icon: 'gpu',
      value: typeof gpu === 'number' ? String(Math.round(gpu)) : '–',
      unit: typeof gpu === 'number' ? '%' : '',
      sub: typeof gpu === 'number'
        ? (typeof gpuTemp === 'number' ? temp(gpuTemp, settings.tempUnit) : '')
        : t('status.gpuNone'),
      series: live.gpu,
    },
    {
      key: 'ram',
      title: 'status.ram',
      icon: 'ram',
      value: typeof ram === 'number' ? ram.toFixed(1) : '–',
      unit: live.ramTotal ? t('home.stat.ramOf', { total: live.ramTotal }) : '',
      sub: typeof ramPct === 'number' ? t(ramPct >= 85 ? 'status.ram.tight' : 'status.ram.ok', { n: Math.round(ramPct) }) : '',
      bar: ramPct,
      series: live.ramUsed,
      max: live.ramTotal || 16,
    },
    {
      key: 'storage',
      title: 'status.storage',
      icon: 'drive',
      value: drives.length > 0 ? sizeWords(drives.reduce((a, d) => a + d.freeBytes, 0)) : '–',
      unit: drives.length > 0 ? t('status.free') : '',
      body: drives.length > 0 ? html`<ul class="vital-drives">${drives.map((d) => driveLine(s, d))}</ul>` : undefined,
    },
    {
      key: 'net',
      title: 'status.net',
      icon: 'network',
      value: rateWords(v?.netDown),
      unit: t('status.down'),
      sub: t('status.up', { rate: rateWords(v?.netUp) }),
      series: s.status.netDown,
      min: 0,
      max: Math.max(1024 * 64, ...s.status.netDown) * 1.1,
      tone: 'orange',
    },
  ];
  return html`${cards.map(card)}`;
}

/** The table's rows. Redrawn in place every 2 seconds. */
export function processRows(rows: ProcessRow[]): SafeHtml {
  if (rows.length === 0) return html`<tr><td colspan="4" class="row-meta">${t('status.proc.none')}</td></tr>`;
  return html`${rows.map((r) => html`
    <tr>
      <th scope="row">${r.name}${r.count > 1 ? html` <span class="proc-count">${t('status.proc.copies', { n: r.count })}</span>` : ''}</th>
      <td class="num">${t('status.proc.mb', { n: Math.round(r.ramMb).toLocaleString('en-US') })}</td>
      <td class="num">${r.cpu.toFixed(1)}</td>
      <td>${r.tag ? html`<span class="tag tag-${TAG_TONE[r.tag]}">${t(TAG_TEXT[r.tag])}</span>` : ''}</td>
    </tr>`)}`;
}

function processTable(s: AppState): SafeHtml {
  const sort = s.status.sort;
  return html`
    <section class="group" aria-labelledby="proc-title">
      <h2 class="group-title" id="proc-title">${t('status.proc.title')}</h2>
      <p class="group-note">${t('status.proc.note')}</p>
      <div class="table-wrap">
        <table class="proc-table">
          <thead>
            <tr>
              ${SORTS.map((c) => html`
                <th scope="col" class="${c.id === 'name' ? '' : 'num'}" aria-sort="${c.id === sort ? (c.id === 'name' ? 'ascending' : 'descending') : 'none'}">
                  <button class="th-sort ${c.id === sort ? 'is-active' : ''}" data-action="sortProcesses" data-arg="${c.id}" data-key="proc-sort-${c.id}">${t(c.label)}</button>
                </th>`)}
              <th scope="col">${t('status.col.badge')}</th>
            </tr>
          </thead>
          <tbody data-tick="proc-body">${processRows(s.status.processes)}</tbody>
        </table>
      </div>
    </section>`;
}

/** One line per SSD: what Windows shares about its health. */
function ssdSection(s: AppState): SafeHtml {
  const list = s.status.ssd;
  return html`
    <section class="group" aria-labelledby="ssd-title">
      <div class="group-head">
        <h2 class="group-title" id="ssd-title">${t('status.ssd.title')}</h2>
        <button class="btn btn-small" data-action="refreshSsd" data-key="ssd-refresh">${icon('refresh')}${t('status.ssd.refresh')}</button>
      </div>
      <p class="group-note">${t('status.ssd.note')}</p>
      ${s.status.ssdError ? html`<p class="callout">${icon('info')}<span>${t('status.ssd.unknown', { why: s.status.ssdError })}</span></p>` : ''}
      ${list && list.length > 0 ? html`
        <ul class="list">
          ${list.map((d) => {
            const unknown = t('status.ssd.couldnt');
            return html`
              <li class="row row-top">
                <div class="row-text">
                  <p class="row-title">${d.name}${d.drives.length > 0 ? html` <span class="row-meta">${d.drives.join(', ')}</span>` : ''}${ssdBadge(list, d.drives[0] ?? '')}</p>
                  <p class="row-sub">${[
                    t('status.ssd.temp', { v: typeof d.temperature === 'number' ? temp(d.temperature, s.settings.tempUnit) : unknown }),
                    t('status.ssd.wear', { v: typeof d.wearUsed === 'number' ? `${d.wearUsed}%` : unknown }),
                    t('status.ssd.errors', { v: typeof d.mediaErrors === 'number' ? String(d.mediaErrors) : unknown }),
                  ].join(' · ')}</p>
                  ${d.problems.length > 0 ? html`<p class="row-sub text-orange">${d.problems.join(' · ')}</p>` : ''}
                </div>
              </li>`;
          })}
        </ul>` : list && !s.status.ssdError ? html`<p class="row-meta">${t('status.ssd.none')}</p>` : ''}
    </section>`;
}

export function renderStatus(s: AppState): SafeHtml {
  const paused = isQuiet(s, false);
  return html`
    <div class="page-head">
      <div class="head-text">
        <h1>${t('status.title')}</h1>
        <p class="lead">${t('status.lead')}</p>
        <p class="hint">${t('status.hint')}</p>
      </div>
    </div>
    ${paused ? html`<p class="callout">${icon('info')}<span>${t('status.paused', { game: s.activeProfile })}</span></p>` : ''}
    <div class="vitals-grid" data-tick="status-cards">${statusCards(s)}</div>
    ${processTable(s)}
    ${ssdSection(s)}
    ${crashesSection(s)}`;
}

/** Swaps the cards and the table's rows without redrawing the page, so
 *  focus, scroll and the sort buttons stay put. */
export function tickStatusPage(root: HTMLElement, s: AppState): void {
  const cards = root.querySelector<HTMLElement>('[data-tick="status-cards"]');
  if (cards) {
    cards.innerHTML = statusCards(s).value;
    applyWidths(cards);
  }
  const body = root.querySelector<HTMLElement>('[data-tick="proc-body"]');
  if (body) body.innerHTML = processRows(s.status.processes).value;
}
