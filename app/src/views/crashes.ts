// Crash explainer section for System Status: shows recent Windows
// Application/System crash and WER events explained in plain words.
// Strictly read-only: never changes drivers, overclocks, or event logs.
import { t } from '../i18n/index.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, CrashReport, ExplainedCrash } from '../types.js';

/** Sample crash report shown in preview mode so users can see the layout. */
export function sampleCrashes(): CrashReport {
  return {
    windowDays: 14,
    totalEvents: 3,
    logError: null,
    crashes: [
      {
        id: 'sample-gpu-tdr',
        time: '2026-12-13T18:40:00Z',
        app: 'cs2.exe',
        module: 'nvwgf2umx.dll',
        code: '0xc0000005',
        kind: 'gpuDriver',
        severity: 'warn',
        title: t('status.crashes.sample1.title'),
        cause: t('status.crashes.sample1.cause'),
        tip: t('status.crashes.sample1.tip'),
        count: 2,
      },
      {
        id: 'sample-hang',
        time: '2026-12-11T21:15:00Z',
        app: 'eldenring.exe',
        module: '',
        code: '',
        kind: 'appHang',
        severity: 'info',
        title: t('status.crashes.sample2.title'),
        cause: t('status.crashes.sample2.cause'),
        tip: t('status.crashes.sample2.tip'),
        count: 1,
      },
    ],
  };
}

/** Short readable date/time from an ISO-8601 UTC string, or empty if invalid. */
export function formatCrashTime(iso: string): string {
  const s = iso.trim();
  if (!s) return '';
  const m = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})/.exec(s);
  return m ? `${m[1]} ${m[2]} UTC` : s.slice(0, 19);
}

function crashMeta(c: ExplainedCrash): string {
  const parts: string[] = [];
  const when = formatCrashTime(c.time);
  if (when) parts.push(when);
  if (c.module) parts.push(c.module);
  if (c.code) parts.push(c.code);
  return parts.join(' · ');
}

function crashRow(c: ExplainedCrash): SafeHtml {
  const tone = c.severity === 'warn' ? 'attention' : 'neutral';
  const countLabel = c.count > 1 ? t('status.crashes.times', { n: c.count }) : '';
  const meta = crashMeta(c);
  return html`
    <li class="row row-top">
      <div class="row-text">
        <p class="row-title">
          ${c.title}
          ${countLabel ? html` <span class="tag tag-${tone}">${countLabel}</span>` : ''}
        </p>
        ${meta ? html`<p class="row-meta">${meta}</p>` : ''}
        <p class="row-sub">${c.cause}</p>
        <p class="row-sub muted">${c.tip}</p>
      </div>
    </li>`;
}

/** What the section shows: real events in the app, sample events in preview. */
export function shownCrashes(s: AppState): CrashReport | null {
  return s.real ? s.status.crashes : (s.status.crashes ?? sampleCrashes());
}

/** The Crash explainer group on System Status. Strictly read-only. */
export function crashesSection(s: AppState): SafeHtml {
  const report = shownCrashes(s);
  const err = s.status.crashesError || report?.logError || '';
  return html`
    <section class="group" aria-labelledby="crashes-title">
      <div class="group-head">
        <h2 class="group-title" id="crashes-title">${t('status.crashes.title')}</h2>
        <button class="btn btn-small" data-action="refreshCrashes" data-key="crashes-refresh">${icon('refresh')}${t('status.crashes.refresh')}</button>
      </div>
      <p class="group-note">${t('status.crashes.note', { days: report?.windowDays ?? 14 })}</p>
      ${err ? html`<p class="callout">${icon('info')}<span>${t('status.crashes.error', { why: err })}</span></p>` : ''}
      ${!report && !err ? html`<p class="row-meta" role="status">${t('status.crashes.loading')}</p>` : ''}
      ${report && report.crashes.length > 0 ? html`
        <ul class="list">${report.crashes.map(crashRow)}</ul>` : ''}
      ${report && report.crashes.length === 0 && !err ? html`<p class="row-meta">${t('status.crashes.none', { days: report.windowDays })}</p>` : ''}
    </section>`;
}
