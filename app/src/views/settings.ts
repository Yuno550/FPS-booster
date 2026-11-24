// Settings, laid out like Apple's System Settings: plain groups of rows,
// a label on the left and the control on the right.
// They're saved on this PC (local storage). Rows for features that aren't
// built yet say so, and their switch is off and locked.
import { toggle } from '../components/controls.js';
import { languages, t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import { APP_VERSION } from '../version.js';
import type { AppState, Settings } from '../types.js';

type BoolSetting = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function row(s: AppState, key: BoolSetting, titleKey: TextKey, descKey: TextKey, notBuilt = false): SafeHtml {
  const title = t(titleKey);
  const desc = t(descKey);
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${title}</p><p class="row-sub">${notBuilt ? `${desc} ${t('settings.notBuilt')}` : desc}</p></div>
      ${toggle({ on: notBuilt ? false : s.settings[key], label: title, action: 'toggleSetting', arg: key, key: `set-${key}`, disabled: notBuilt })}
    </li>`;
}

function undoRow(s: AppState): SafeHtml {
  const busy = s.busy === 'undo';
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${t('settings.undo')}</p>
        <p class="row-sub" id="undo-note">${s.real
          ? t('settings.undo.sub')
          : t('settings.undo.preview')}</p>
      </div>
      <button class="btn btn-small" data-action="undoAll" data-key="undo" aria-describedby="undo-note"
        ${!s.real || s.busy !== null ? html`aria-disabled="true"` : ''}>${busy ? t('settings.undo.busy') : t('settings.undo.button')}</button>
    </li>`;
}

function samplePcRow(s: AppState, id: string, title: string, desc: string): SafeHtml {
  const on = s.samplePc === id;
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${title}</p><p class="row-sub">${desc}</p></div>
      ${on
        ? html`<span class="tag tag-on">${t('settings.showing')}</span>`
        : html`<button class="btn btn-small" data-action="previewPc" data-arg="${id}" data-key="sample-${id}">${t('settings.show')}</button>`}
    </li>`;
}

function info(label: TextKey, value: string): SafeHtml {
  return html`<li class="row"><div class="row-text"><p class="row-title">${t(label)}</p></div><p class="row-value muted">${value}</p></li>`;
}

/** Only shows once a second language has been added. */
function languageRow(s: AppState): SafeHtml {
  if (languages.length < 2) return html``;
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${t('settings.language')}</p></div>
      <div class="segmented" role="group" aria-label="${t('settings.language')}">
        ${languages.map((l) => html`
          <button class="seg ${s.settings.language === l.code ? 'is-active' : ''}" aria-pressed="${String(s.settings.language === l.code)}"
            data-action="setLanguage" data-arg="${l.code}" data-key="lang-${l.code}" lang="${l.code}">${l.name}</button>`)}
      </div>
    </li>`;
}

export function renderSettings(s: AppState): SafeHtml {
  return html`
    <header class="page-head">
      <h1>${t('settings.title')}</h1>
    </header>

    <section class="group" aria-labelledby="set-general">
      <h2 class="group-title" id="set-general">${t('settings.general')}</h2>
      <ul class="list">
        ${row(s, 'scanOnLaunch', 'settings.scanOnLaunch', 'settings.scanOnLaunch.sub')}
        ${row(s, 'startWithWindows', 'settings.startWithWindows', 'settings.startWithWindows.sub', true)}
        ${languageRow(s)}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-safety">
      <h2 class="group-title" id="set-safety">${t('settings.safety')}</h2>
      <ul class="list">
        ${undoRow(s)}
        ${row(s, 'restorePoint', 'settings.restorePoint', 'settings.restorePoint.sub')}
      </ul>
      <p class="group-note">${t('settings.safety.note')}</p>
    </section>

    <section class="group" aria-labelledby="set-gm">
      <h2 class="group-title" id="set-gm">${t('settings.gameMode')}</h2>
      <ul class="list">
        ${row(s, 'gameModePausesApps', 'settings.pauseApps', 'settings.pauseApps.sub', true)}
        ${row(s, 'gameModePowerPlan', 'settings.powerPlan', 'settings.powerPlan.sub')}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-display">
      <h2 class="group-title" id="set-display">${t('settings.display')}</h2>
      <ul class="list">
        <li class="row">
          <div class="row-text"><p class="row-title">${t('settings.temperature')}</p></div>
          <div class="segmented" role="group" aria-label="${t('settings.temperatureUnit')}">
            ${(['C', 'F'] as const).map((u) => html`
              <button class="seg ${s.settings.tempUnit === u ? 'is-active' : ''}" aria-pressed="${String(s.settings.tempUnit === u)}"
                data-action="setTempUnit" data-arg="${u}" data-key="unit-${u}">°${u}</button>`)}
          </div>
        </li>
        ${row(s, 'reduceMotion', 'settings.reduceMotion', 'settings.reduceMotion.sub')}
      </ul>
    </section>

    ${s.real ? '' : html`
      <section class="group" aria-labelledby="set-sample">
        <h2 class="group-title" id="set-sample">${t('settings.samplePcs')}</h2>
        <p class="group-note">${t('settings.samplePcs.note')}</p>
        <ul class="list">
          ${samplePcRow(s, 'desktop', t('settings.sample.desktop'), 'NVIDIA GeForce RTX 3060')}
          ${samplePcRow(s, 'gaming', t('settings.sample.gaming'), 'NVIDIA GeForce RTX 4060 Laptop GPU')}
          ${samplePcRow(s, 'builtin', t('settings.sample.builtin'), t('settings.sample.builtin.sub'))}
        </ul>
      </section>`}

    <section class="group" aria-labelledby="set-pc">
      <h2 class="group-title" id="set-pc">${t('settings.thisPc')}</h2>
      <ul class="list">
        ${info('settings.pc.name', s.pc.name)}
        ${info('settings.pc.type', s.pc.kind)}
        ${info('settings.pc.windows', s.pc.os)}
        ${info('settings.pc.cpu', s.pc.cpu)}
        ${info('settings.pc.gpu', s.pc.gpu)}
        ${info('settings.pc.ram', s.pc.ram)}
        ${info('settings.pc.storage', s.pc.storage)}
      </ul>
      <p class="group-note">${s.real
        ? t('settings.version.real', { name: 'FrameForge', version: APP_VERSION })
        : t('settings.version.preview', { name: 'FrameForge', version: APP_VERSION })}</p>
      <div class="report-row">
        <button class="btn" data-action="copyReport" data-key="copy-report" ${s.scan.found.length === 0 ? html`aria-disabled="true"` : ''}>${icon('copy')}<span>${t('settings.copyReport')}</span></button>
        <p class="hint">${t('settings.copyReport.sub')}</p>
      </div>
      ${s.reportText ? html`<label class="report-box"><span class="hint">${t('settings.copyReport.fallback')}</span>
        <textarea readonly rows="10" data-key="report-text">${s.reportText}</textarea></label>` : ''}
    </section>`;
}
