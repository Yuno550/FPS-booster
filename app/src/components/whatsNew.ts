// What's new: each version's changes from CHANGELOG.md (made into
// src/changelog.ts at build time), split into New, Bug fixes, Quality of
// life and Known limits. The newest version is open; older ones fold.
import { changelog } from '../changelog.js';
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { html, SafeHtml } from '../ui.js';
import type { ChangelogPart, ChangelogVersion } from '../types.js';

const KIND_TITLE: Record<ChangelogVersion['sections'][number]['kind'], TextKey> = {
  new: 'whatsNew.new',
  fixed: 'whatsNew.fixed',
  qol: 'whatsNew.qol',
  limits: 'whatsNew.limits',
};

/** The order the sections show in, whatever order the file has them. */
const ORDER: ChangelogVersion['sections'][number]['kind'][] = ['new', 'qol', 'fixed', 'limits'];

function item(parts: ChangelogPart[]): SafeHtml {
  return html`<li>${parts.map((p) => (p.bold ? html`<strong>${p.text}</strong>` : html`${p.text}`))}</li>`;
}

function versionBody(v: ChangelogVersion, idBase: string): SafeHtml {
  const sections = [...v.sections].sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind));
  return html`
    ${v.summary ? html`<p class="group-note">${v.summary}</p>` : ''}
    ${sections.map((sec) => html`
      <div class="news-section news-${sec.kind}">
        <h4 class="news-kind" id="${idBase}-${sec.kind}">${t(KIND_TITLE[sec.kind])}</h4>
        ${sec.groups.map((g) => html`
          ${g.title ? html`<p class="news-group">${g.title}</p>` : ''}
          <ul class="news-list" aria-labelledby="${idBase}-${sec.kind}">${g.items.map(item)}</ul>`)}
      </div>`)}`;
}

function versionTitle(v: ChangelogVersion): string {
  return v.date
    ? t('whatsNew.version', { version: v.version, date: v.date })
    : t('whatsNew.versionUnreleased', { version: v.version });
}

/** The list of versions. `list` is for the tests; the app uses the file. */
export function whatsNew(list: ChangelogVersion[] = changelog): SafeHtml {
  if (list.length === 0) return html`<p class="group-note">${t('whatsNew.empty')}</p>`;
  const [first, ...older] = list;
  return html`
    <div class="news">
      <h3 class="news-version">${versionTitle(first!)}</h3>
      ${versionBody(first!, 'news-0')}
      ${older.map((v, i) => html`
        <details class="news-older">
          <summary class="news-version">${versionTitle(v)}</summary>
          ${versionBody(v, `news-${i + 1}`)}
        </details>`)}
    </div>`;
}
