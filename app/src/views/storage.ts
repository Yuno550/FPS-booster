// Storage Map: what fills a drive, as a ranked list and a map of boxes.
// The layout is core/src/treemap.rs (the preview's copy is treemap.ts),
// the scan is core/src/storage_walk.rs plus a read-only walk on the
// Windows side. Nothing here deletes anything: the only thing a box can do
// is open its folder in File Explorer.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { sizeWords } from '../format.js';
import { MAP_H, MAP_W } from '../treemap.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, DriveSpace, MapCategory, MapEntry, MapView, SsdHealth } from '../types.js';

export const CATEGORY_TEXT: Record<MapCategory, TextKey> = {
  games: 'storage.cat.games',
  caches: 'storage.cat.caches',
  media: 'storage.cat.media',
  system: 'storage.cat.system',
};

/** The order the legend shows them in. */
const CATEGORIES: MapCategory[] = ['games', 'caches', 'media', 'system'];

const SSD_TEXT: Record<SsdHealth['status'], TextKey> = {
  good: 'storage.ssd.good',
  warn: 'storage.ssd.warn',
  bad: 'storage.ssd.warn',
  info: 'storage.ssd.unknown',
  unknown: 'storage.ssd.unknown',
};

/** The SSD that holds `drive` ("C:"), if Windows said. */
export function ssdFor(list: SsdHealth[] | null, drive: string): SsdHealth | undefined {
  return list?.find((d) => d.drives.some((x) => x.toUpperCase() === drive.toUpperCase()));
}

/** A small health badge for one drive. Nothing when Windows didn't say which disk it is. */
export function ssdBadge(list: SsdHealth[] | null, drive: string): SafeHtml {
  const d = ssdFor(list, drive);
  if (!d) return html``;
  const tone = d.status === 'good' ? 'good' : d.status === 'warn' || d.status === 'bad' ? 'attention' : 'neutral';
  return html`<span class="tag tag-result tag-${tone}" title="${d.name}">${t(SSD_TEXT[d.status])}</span>`;
}

/** One entry's name: "Everything else" adds up the small ones. */
function entryName(e: MapEntry): string {
  return e.id === null ? t('storage.rest', { n: e.restCount }) : e.name;
}

/** Size and share, for the list and a box's hover. */
function sizeLine(e: MapEntry): string {
  return t('storage.size', { size: sizeWords(e.bytes), share: e.share.toFixed(1) });
}

function driveCard(s: AppState, d: DriveSpace): SafeHtml {
  const used = d.sizeBytes > 0 ? Math.round(((d.sizeBytes - d.freeBytes) / d.sizeBytes) * 100) : 0;
  const picked = s.storage.drive === d.drive;
  const roles = [d.system ? t('storage.drive.windows') : '', d.games ? t('storage.drive.games') : ''].filter(Boolean).join(' · ');
  return html`
    <li>
      <button class="drive ${picked ? 'is-picked' : ''}" data-action="pickStorageDrive" data-arg="${d.drive}" data-key="drive-${d.drive}"
        aria-pressed="${String(picked)}">
        <span class="drive-top">${icon('drive')}<b>${d.drive}</b>${ssdBadge(s.status.ssd, d.drive)}</span>
        <span class="bar" aria-hidden="true"><span class="bar-fill" data-w="${used}"></span></span>
        <span class="drive-sub">${t('storage.drive.free', { free: sizeWords(d.freeBytes), size: sizeWords(d.sizeBytes) })}</span>
        ${roles ? html`<span class="drive-sub">${roles}</span>` : ''}
      </button>
    </li>`;
}

/** What the scan is doing, or how it ended. */
function progressLine(s: AppState): SafeHtml {
  const p = s.storage.progress;
  if (!p) return html``;
  if (p.running) {
    return html`
      <div class="strip storage-progress" role="status">
        <span class="progress progress-busy" aria-hidden="true"><span></span></span>
        <span>${t('storage.reading', { drive: p.drive, n: p.items.toLocaleString('en-US'), s: p.seconds })}</span>
        <button class="btn btn-small" data-action="stopStorage" data-key="storage-stop">${t('storage.stop')}</button>
      </div>`;
  }
  const lines: string[] = [];
  if (p.error) lines.push(t('storage.failed', { why: p.error }));
  else if (p.cancelled) lines.push(t('storage.stopped'));
  else if (p.partial) lines.push(t('storage.partial'));
  if (p.denied > 0) lines.push(t('storage.denied', { n: p.denied.toLocaleString('en-US') }));
  if (lines.length === 0) return html``;
  return html`<p class="callout">${icon('info')}<span>${lines.join(' ')}</span></p>`;
}

/** The trail of folders, each one a way back up. */
function crumbs(v: MapView): SafeHtml {
  return html`
    <nav class="crumbs" aria-label="${t('storage.crumbs')}">
      <ol>
        ${v.crumbs.map((c, i) => {
          const last = i === v.crumbs.length - 1;
          return html`<li>${last
            ? html`<span aria-current="location">${c.name}</span>`
            : html`<button class="link" data-action="storageGo" data-arg="${c.id}" data-key="crumb-${c.id}">${c.name}</button>${icon('chevron')}`}</li>`;
        })}
      </ol>
    </nav>`;
}

/** The ranked list on the left: the same boxes, biggest first, one per row. */
function ranked(s: AppState, v: MapView): SafeHtml {
  const busy = s.storage.busy;
  return html`
    <ol class="map-list" aria-label="${t('storage.listLabel')}">
      ${v.entries.map((e) => {
        const name = entryName(e);
        const canOpen = e.id !== null && e.isDir;
        return html`
          <li class="map-row">
            <span class="cat-dot cat-${e.id === null ? 'rest' : e.category}" aria-hidden="true"></span>
            ${canOpen
              ? html`<button class="map-name link" data-action="storageGo" data-arg="${e.id}" data-key="map-go-${e.id}" ${busy ? html`aria-disabled="true"` : ''}>${name}</button>`
              : html`<span class="map-name">${name}</span>`}
            <span class="map-size">${sizeLine(e)}</span>
            <span class="bar map-bar" aria-hidden="true"><span class="bar-fill cat-${e.id === null ? 'rest' : e.category}" data-w="${Math.max(1, Math.round(e.share))}"></span></span>
            ${e.id !== null && !e.isDir
              ? html`<button class="icon-btn" data-action="storageOpen" data-arg="${e.id}" data-key="map-open-${e.id}"
                  title="${t('storage.showFile')}" aria-label="${t('storage.showFileNamed', { name })}">${icon('folder')}</button>`
              : ''}
          </li>`;
      })}
    </ol>`;
}

/** The map on the right. A box is a shortcut for its row in the list, so
 *  the map itself is hidden from screen readers (the list says the same). */
function boxes(v: MapView): SafeHtml {
  const gap = 2;
  return html`
    <svg class="treemap" viewBox="0 0 ${MAP_W} ${MAP_H}" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      ${v.entries.map((e) => {
        const tile = e.tile;
        if (!tile) return '';
        const x = tile.x * MAP_W + gap;
        const y = tile.y * MAP_H + gap;
        const w = Math.max(0, tile.w * MAP_W - gap * 2);
        const h = Math.max(0, tile.h * MAP_H - gap * 2);
        const name = entryName(e);
        const drill = e.id !== null && e.isDir;
        const label = w > 110 && h > 46;
        return html`
          <g class="tile tile-${e.id === null ? 'rest' : e.category} ${drill ? 'tile-drill' : ''}" ${drill ? html`data-action="storageGo" data-arg="${e.id}"` : ''}>
            <title>${name}: ${sizeLine(e)}</title>
            <rect x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="${Math.min(8, w / 4, h / 4).toFixed(1)}"/>
            ${label ? html`
              <text class="tile-name" x="${(x + 10).toFixed(1)}" y="${(y + 22).toFixed(1)}">${name.length > 26 ? `${name.slice(0, 25)}…` : name}</text>
              <text class="tile-size" x="${(x + 10).toFixed(1)}" y="${(y + 40).toFixed(1)}">${sizeWords(e.bytes)}</text>` : ''}
          </g>`;
      })}
    </svg>`;
}

function legend(): SafeHtml {
  return html`
    <ul class="map-legend" aria-label="${t('storage.legend')}">
      ${CATEGORIES.map((c) => html`<li><span class="cat-dot cat-${c}" aria-hidden="true"></span>${t(CATEGORY_TEXT[c])}</li>`)}
    </ul>`;
}

function mapCard(s: AppState, v: MapView): SafeHtml {
  const here = v.crumbs[v.crumbs.length - 1];
  return html`
    <section class="card map-card" aria-labelledby="map-title">
      <div class="card-top">
        <h2 class="group-title" id="map-title">${t('storage.mapTitle', { name: here?.name ?? '', size: sizeWords(v.bytes) })}</h2>
        <div class="row-actions">
          ${v.crumbs.length > 1 ? html`<button class="btn btn-small" data-action="storageGo" data-arg="${v.crumbs[v.crumbs.length - 2].id}" data-key="map-up">${icon('arrowUp')}${t('storage.up')}</button>` : ''}
          <button class="btn btn-small" data-action="storageOpen" data-arg="${v.id}" data-key="map-open-here">${icon('folder')}${t('storage.openHere')}</button>
        </div>
      </div>
      ${crumbs(v)}
      ${v.needsScan
        ? html`
          <div class="strip">
            <span>${t('storage.needsScan')}</span>
            <button class="btn btn-small btn-primary" data-action="storageCloser" data-key="map-closer" ${s.storage.busy ? html`aria-disabled="true"` : ''}>${icon('scan')}${s.storage.busy ? t('storage.closerBusy') : t('storage.closer')}</button>
          </div>`
        : ''}
      ${v.entries.length === 0 && !v.needsScan ? html`<p class="row-meta">${t('storage.empty')}</p>` : ''}
      ${v.entries.length > 0 ? html`<div class="map-wrap">${ranked(s, v)}${boxes(v)}</div>${legend()}` : ''}
    </section>`;
}

export function renderStorage(s: AppState): SafeHtml {
  const st = s.storage;
  const running = !!st.progress?.running;
  const head = html`
    <div class="page-head">
      <div class="head-text">
        <h1>${t('storage.title')}</h1>
        <p class="lead">${t('storage.lead')}</p>
        <p class="hint">${t('storage.hint')}</p>
      </div>
      <div class="head-actions">
        <button class="btn btn-primary" data-action="scanStorage" data-key="storage-scan" ${running || !st.drive ? html`aria-disabled="true"` : ''}>
          ${icon('scan')}${st.view ? t('storage.scanAgain', { drive: st.drive }) : t('storage.scan', { drive: st.drive || '…' })}
        </button>
      </div>
    </div>`;
  const error = st.error ? html`<p class="callout">${icon('warn')}<span>${t('storage.error', { why: st.error })}</span></p>` : '';
  return html`
    ${head}
    ${error}
    ${st.drives.length > 0
      ? html`<ul class="drives" aria-label="${t('storage.drives')}">${st.drives.map((d) => driveCard(s, d))}</ul>`
      : html`<ul class="list"><li class="row row-loading"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li></ul>`}
    ${progressLine(s)}
    ${st.view ? mapCard(s, st.view) : running ? '' : html`<div class="map-empty">${icon('scan')}<p>${t('storage.before')}</p></div>`}
    <section class="group" aria-labelledby="storage-never">
      <h2 class="group-title" id="storage-never">${t('storage.never.title')}</h2>
      <p class="group-note">${t('storage.never')}</p>
    </section>`;
}
