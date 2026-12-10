// "How to use TweakHawk": a short guide, one card per step, with Back and
// Next. Opened from the first-run welcome, the Guide button in the top bar,
// and Settings > General. It changes nothing by itself: "Take me there" only
// opens a screen, and the safety point step uses the same switch and the
// same recovery kit button as Settings > Safety.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon, IconName } from '../icons.js';
import { isBusy } from '../busy.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Route, SettingsArea } from '../types.js';

export interface GuideStep {
  id: string;
  icon: IconName;
  title: TextKey;
  what: TextKey;
  how: TextKey;
  /** The screen "Take me there" opens, if any. */
  go?: Route;
  /** For Settings: which part opens. */
  area?: SettingsArea;
  /** The step that makes a safety point, with the switch on the card. */
  safety?: boolean;
}

/** The steps, in the order a new person does them. */
export const GUIDE_STEPS: readonly GuideStep[] = [
  { id: 'check', icon: 'scan', title: 'guide.check.title', what: 'guide.check.what', how: 'guide.check.how', go: 'home' },
  { id: 'safety', icon: 'shield', title: 'guide.safety.title', what: 'guide.safety.what', how: 'guide.safety.how', go: 'settings', area: 'safety', safety: true },
  { id: 'test', icon: 'benchmark', title: 'guide.test.title', what: 'guide.test.what', how: 'guide.test.how', go: 'results' },
  { id: 'fixes', icon: 'fixes', title: 'guide.fixes.title', what: 'guide.fixes.what', how: 'guide.fixes.how', go: 'fixes' },
  { id: 'keep', icon: 'check', title: 'guide.keep.title', what: 'guide.keep.what', how: 'guide.keep.how' },
  { id: 'extras', icon: 'gpu', title: 'guide.extras.title', what: 'guide.extras.what', how: 'guide.extras.how', go: 'presets' },
  { id: 'undo', icon: 'undo', title: 'guide.undo.title', what: 'guide.undo.what', how: 'guide.undo.how', go: 'settings', area: 'safety' },
];

/** A step number that's always in range. */
export function guideIndex(n: number): number {
  if (!Number.isInteger(n)) return 0;
  return Math.min(Math.max(n, 0), GUIDE_STEPS.length - 1);
}

/** The recovery kit's own notice, shown on the safety point card so the
 *  person sees it worked without closing the guide. */
function recoveryNews(s: AppState): SafeHtml {
  const n = s.notice;
  const ours = [t('notice.recoveryMade'), t('notice.recoveryFailed'), t('notice.recoveryPreview')];
  if (!n || !ours.includes(n.title)) return html``;
  return html`
    <div class="guide-news guide-news-${n.tone}" role="status">
      <p class="guide-news-title">${n.title}</p>
      ${n.lines.map((l) => html`<p class="hint">${l}</p>`)}
    </div>`;
}

/** The switch and recovery kit, right on the safety point card. */
function safetyTools(s: AppState): SafeHtml {
  const on = s.settings.restorePoint;
  const busy = isBusy(s);
  return html`
    <div class="guide-safety">
      <label class="confirm-box">
        <input type="checkbox" data-action="toggleSetting" data-arg="restorePoint" data-key="howto-restore" ${on ? html`checked` : ''}>
        <span>
          <span class="confirm-box-title">${t('settings.restorePoint')} <span class="tag tag-safety">${t('guide.safetyTag')}</span></span>
          <span class="confirm-box-sub">${on ? t('guide.safety.on') : t('guide.safety.off')}</span>
        </span>
      </label>
      ${s.real && s.scan.phase === 'done' && !s.isAdmin ? html`<p class="hint text-orange">${t('guide.safety.notAdmin')}</p>` : ''}
      <div class="guide-kit">
        <button class="btn btn-small" data-action="exportRecovery" data-key="howto-kit" ${busy ? html`aria-disabled="true"` : ''}>
          ${s.busy === 'recovery' ? t('settings.recovery.busy') : t('settings.recovery')}</button>
        <p class="hint">${t('guide.safety.kit')}</p>
      </div>
      ${recoveryNews(s)}
    </div>`;
}

/** The guide dialog. The rest of the app is inert behind it (see main.ts). */
export function guide(s: AppState): SafeHtml {
  const i = guideIndex(s.howToStep);
  const step = GUIDE_STEPS[i];
  const first = i === 0;
  const last = i === GUIDE_STEPS.length - 1;
  return html`
    <div class="welcome guide" role="dialog" aria-modal="true" aria-labelledby="guide-title" aria-describedby="guide-what">
      <div class="welcome-card confirm-card guide-card">
        <div class="guide-top">
          <p class="hint" id="guide-count">${t('guide.count', { n: String(i + 1), total: String(GUIDE_STEPS.length) })}</p>
          <button class="link" data-action="closeHowTo" data-key="howto-close">${t('guide.close')}</button>
        </div>
        <ol class="guide-dots" aria-label="${t('guide.steps')}">
          ${GUIDE_STEPS.map((g, n) => html`
            <li><button class="guide-dot ${n === i ? 'is-active' : ''} ${g.safety ? 'is-safety' : ''}" data-action="howToStep" data-arg="${String(n)}" data-key="howto-dot-${g.id}"
              aria-label="${t(g.title)}" ${n === i ? html`aria-current="step"` : ''}></button></li>`)}
        </ol>
        <span class="confirm-icon" aria-hidden="true">${icon(step.icon)}</span>
        <h1 id="guide-title">${t(step.title)}${step.safety ? html` <span class="tag tag-safety">${t('guide.safetyTag')}</span>` : ''}</h1>
        <p class="lead" id="guide-what">${t(step.what)}</p>
        <div class="guide-how">
          <p class="guide-how-title">${t('guide.how')}</p>
          <p>${t(step.how)}</p>
        </div>
        ${step.safety ? safetyTools(s) : ''}
        <div class="confirm-actions guide-actions">
          ${step.go ? html`<button class="btn guide-go" data-action="howToGo" data-key="howto-go">${t('guide.go')}</button>` : ''}
          <span class="guide-spacer"></span>
          ${first ? '' : html`<button class="btn" data-action="howToStep" data-arg="back" data-key="howto-back">${t('guide.back')}</button>`}
          ${last
            ? html`<button class="btn btn-primary" data-action="closeHowTo" data-key="howto-next">${t('guide.done')}</button>`
            : html`<button class="btn btn-primary" data-action="howToStep" data-arg="next" data-key="howto-next">${t('guide.next')}</button>`}
        </div>
      </div>
    </div>`;
}
