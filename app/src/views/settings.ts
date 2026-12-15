// Settings: a list of parts on the left, and plain groups of rows on the
// right, each with a label on the left and the control on the right.
// They're saved on this PC (local storage). Rows for features that aren't
// built yet say so, and their switch is off and locked.
import { isBusy } from '../busy.js';
import { toggle } from '../components/controls.js';
import { languages, t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import { APP_VERSION } from '../version.js';
import { dateTime } from '../format.js';
import { looksTechnical, plainValue } from '../plainValues.js';
import { whatsNew } from '../components/whatsNew.js';
import { noteLines, percent } from '../updates.js';
import { STRIP_CORNERS } from '../stripText.js';
import { batteryGroups } from './battery.js';
import { wakeGroup } from './wake.js';
import { storageSenseGroup } from './storageSense.js';
import type { AppState, ChangeRow, Settings, SettingsArea, StripCorner } from '../types.js';

type BoolSetting = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function row(s: AppState, key: BoolSetting, titleKey: TextKey, descKey: TextKey, notBuilt = false, tag?: TextKey): SafeHtml {
  const title = t(titleKey);
  const desc = t(descKey);
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${title}${tag ? html` <span class="tag tag-safety">${t(tag)}</span>` : ''}</p><p class="row-sub">${notBuilt ? `${desc} ${t('settings.notBuilt')}` : desc}</p></div>
      ${toggle({ on: notBuilt ? false : s.settings[key], label: title, action: 'toggleSetting', arg: key, key: `set-${key}`, disabled: notBuilt })}
    </li>`;
}

/** "Start with Windows": in the app, the switch shows Windows' startup list,
 *  and turning it on asks first. The preview flips a saved setting only. */
function startupRow(s: AppState): SafeHtml {
  const title = t('settings.startWithWindows');
  const on = s.real ? s.startup?.on === true : s.settings.startWithWindows;
  const busy = s.real && isBusy(s);
  const notes: string[] = [];
  if (s.real && s.startupUnread) notes.push(t('settings.startWithWindows.unread'));
  if (s.real && s.startup?.otherCopy) notes.push(t('settings.startWithWindows.otherCopy'));
  if (s.real && s.startup?.on && s.startup.offInTaskManager) notes.push(t('settings.startWithWindows.offInTm'));
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${title}</p>
        <p class="row-sub">${s.busy === 'startup' ? t('settings.startWithWindows.busy') : t('settings.startWithWindows.sub')}</p>
        ${notes.map((n) => html`<p class="row-sub">${n}</p>`)}
      </div>
      ${toggle({ on, label: title, action: 'toggleSetting', arg: 'startWithWindows', key: 'set-startWithWindows', busy })}
    </li>
    ${s.startupAsk ? html`
      <li class="row row-top ask" role="group" aria-label="${title}">
        <div class="row-text"><p class="row-sub">${t('settings.startWithWindows.ask')}</p></div>
        <div class="ask-buttons">
          <button class="btn btn-small btn-primary" data-action="setStartup" data-arg="on" data-key="startup-on"
            ${busy ? html`aria-disabled="true"` : ''}>${t('settings.startWithWindows.turnOn')}</button>
          <button class="btn btn-small" data-action="cancelStartup" data-key="startup-cancel">${t('settings.cancel')}</button>
        </div>
      </li>` : ''}`;
}

const CORNER_TEXT: Record<StripCorner, TextKey> = {
  topLeft: 'settings.gameStrip.topLeft',
  topRight: 'settings.gameStrip.topRight',
  bottomLeft: 'settings.gameStrip.bottomLeft',
  bottomRight: 'settings.gameStrip.bottomRight',
};

/** The game strip: its switch, which corner, and where it can show. */
function stripGroup(s: AppState): SafeHtml {
  return html`
    <section class="group" aria-labelledby="set-strip">
      <h2 class="group-title" id="set-strip">${t('settings.gameStrip.group')}</h2>
      <p class="group-note">${t('settings.gameStrip.note')}</p>
      <ul class="list">
        ${row(s, 'gameStrip', 'settings.gameStrip', 'settings.gameStrip.sub')}
        <li class="row">
          <div class="row-text"><p class="row-title">${t('settings.gameStrip.corner')}</p></div>
          <div class="segmented" role="group" aria-label="${t('settings.gameStrip.corner')}">
            ${STRIP_CORNERS.map((c) => html`
              <button class="seg ${s.settings.gameStripCorner === c ? 'is-active' : ''}" aria-pressed="${String(s.settings.gameStripCorner === c)}"
                data-action="setStripCorner" data-arg="${c}" data-key="strip-${c}">${t(CORNER_TEXT[c])}</button>`)}
          </div>
        </li>
        <li class="row strip-preview-row">
          <div class="strip-preview" aria-hidden="true">
            <div class="strip-preview-bar pos-${s.settings.gameStripCorner}">
              <span>CPU <b>24%</b></span><span>GPU <b>61%</b></span><span>RAM <b>8.4G</b></span>
            </div>
            <span class="strip-preview-label">${t('settings.gameStrip.preview')}</span>
          </div>
        </li>
      </ul>
    </section>`;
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
        ${!s.real || isBusy(s) ? html`aria-disabled="true"` : ''}>${busy ? t('settings.undo.busy') : t('settings.undo.button')}</button>
    </li>`;
}

/** Export recovery kit: a folder in Documents to keep. Only the app writes it. */
function recoveryRow(s: AppState): SafeHtml {
  const busy = s.busy === 'recovery';
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${t('settings.recovery')}</p>
        <p class="row-sub" id="recovery-note">${s.real ? t('settings.recovery.sub') : t('settings.recovery.preview')}</p>
      </div>
      <button class="btn btn-small" data-action="exportRecovery" data-key="recovery" aria-describedby="recovery-note"
        ${s.real && isBusy(s) ? html`aria-disabled="true"` : ''}>${busy ? t('settings.recovery.busy') : t('settings.recovery.button')}</button>
    </li>`;
}

const STATUS_KEYS: Record<ChangeRow['status'], TextKey> = {
  applied: 'settings.history.applied', 'put-back': 'settings.history.putBack', failed: 'settings.history.failed',
};
const STATUS_TONE: Record<ChangeRow['status'], string> = { applied: 'neutral', 'put-back': 'good', failed: 'bad' };

/** One History line: when, what, Before -> After, how it went, Put back. */
function changeRow(s: AppState, c: ChangeRow): SafeHtml {
  const id = `${c.kind}:${c.key}`;
  const busy = isBusy(s);
  const values = (before: string, after: string) => html`<span>${before}</span><span class="change-arrow" aria-hidden="true">→</span><span class="sr-only"> ${t('settings.history.to')} </span><span class="change-after${c.status === 'failed' ? ' change-after-failed' : ''}">${after}</span>`;
  // Raw registry values ("AppCaptureEnabled: 0") wait under Technical details.
  const raw = c.status !== 'failed' && (looksTechnical(c.before) || looksTechnical(c.after));
  const plain = c.status === 'put-back'
    ? values(t('settings.history.ours'), t('settings.history.yoursBack'))
    : values(t('settings.history.yours'), t('settings.history.ours'));
  return html`
    <li class="row row-top">
      <div class="row-text">
        <p class="change-when">${dateTime(c.at)}${c.source === 'script' ? html` · ${t('settings.history.byScript')}` : ''}</p>
        <p class="row-title">${c.name} <span class="tag tag-result tag-${STATUS_TONE[c.status]}">${t(STATUS_KEYS[c.status])}</span></p>
        ${raw
          ? html`<p class="change-values">${plain}</p>
            <details class="tech"><summary>${t('preview.technical')}</summary><p class="change-values mono">${values(c.before, c.after)}</p></details>`
          : html`<p class="change-values">${values(plainValue(c.before), plainValue(c.after))}</p>`}
      </div>
      ${c.canPutBack
        ? html`<button class="btn btn-small" data-action="putBackChange" data-arg="${id}" data-key="putback-${id}"
            aria-label="${t('settings.history.putBackLabel', { name: c.name })}" ${busy ? html`aria-disabled="true"` : ''}>${t('settings.history.putBackButton')}</button>`
        : ''}
    </li>`;
}

function historySafetyCards(s: AppState): SafeHtml {
  const undoBusy = s.busy === 'undo';
  const recBusy = s.busy === 'recovery';
  return html`
    <section class="safety-grid" aria-label="${t('settings.safety')}">
      <article class="card safety-tile safety-tile-undo">
        <div class="safety-tile-head">
          <span class="safety-kicker">${t('history.safety.fullRollback')}</span>
        </div>
        <h3 class="safety-tile-title">${t('settings.undo')}</h3>
        <p class="card-sub">${s.real ? t('settings.undo.sub') : t('settings.undo.preview')}</p>
        <div class="card-actions">
          <button class="btn btn-small btn-danger" data-action="undoAll" data-key="history-undo"
            ${!s.real || isBusy(s) ? html`aria-disabled="true"` : ''}>${undoBusy ? t('settings.undo.busy') : t('settings.undo.button')}</button>
        </div>
      </article>
      <article class="card safety-tile">
        <div class="safety-tile-head">
          <span class="safety-kicker">${t('history.safety.systemProtection')}</span>
          <span class="tag tag-safety">${t('guide.safetyTag')}</span>
        </div>
        <h3 class="safety-tile-title">${t('settings.restorePoint')}</h3>
        <p class="card-sub">${t('settings.restorePoint.sub')}</p>
        <div class="card-actions">
          ${toggle({ on: s.settings.restorePoint, label: t('settings.restorePoint'), action: 'toggleSetting', arg: 'restorePoint', key: 'history-restorePoint' })}
        </div>
      </article>
      <article class="card safety-tile">
        <div class="safety-tile-head">
          <span class="safety-kicker">${t('history.safety.offlineFailsafe')}</span>
        </div>
        <h3 class="safety-tile-title">${t('settings.recovery')}</h3>
        <p class="card-sub">${s.real ? t('settings.recovery.sub') : t('settings.recovery.preview')}</p>
        <div class="card-actions">
          <button class="btn btn-small" data-action="exportRecovery" data-key="history-recovery"
            ${s.real && isBusy(s) ? html`aria-disabled="true"` : ''}>${recBusy ? t('settings.recovery.busy') : t('settings.recovery.button')}</button>
        </div>
      </article>
    </section>`;
}

/** Settings > History: every change TweakHawk (or the script) made or put
 *  back, newest first. Put back runs the same checked Undo as the rest of
 *  the app. */
function historyArea(s: AppState): SafeHtml {
  const rows = s.changes;
  return html`
    <section class="group" aria-labelledby="set-history">
      <h2 class="group-title" id="set-history">${t('settings.history')}</h2>
      ${historySafetyCards(s)}
      <p class="group-note">${s.real ? t('settings.history.note') : t('settings.history.preview')}</p>
      ${s.changesError ? html`<p class="group-note text-orange" role="status">${t('settings.history.error', { error: s.changesError })}</p>` : ''}
      ${rows === null
        ? html`<p class="group-note" role="status">${t('settings.history.loading')}</p>`
        : rows.length === 0
          ? html`<p class="group-note">${t('settings.history.empty')}</p>`
          : html`<ul class="list timeline">${rows.map((c) => changeRow(s, c))}</ul>`}
    </section>`;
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

/** Settings > Updates and what's new: this version, the check-at-start
 *  switch, Check now, a newer version with its notes and Update now, then
 *  every version's changes. */
function updatesArea(s: AppState): SafeHtml {
  const u = s.update;
  const busy = isBusy(s);
  const checking = u.phase === 'checking';
  const installing = u.phase === 'installing';
  const pct = percent(u.progress);
  let status: SafeHtml = html``;
  if (checking) status = html`<p class="row-sub" role="status">${t('updates.checking')}</p>`;
  else if (u.phase === 'none') status = html`<p class="row-sub text-good" role="status">${t('updates.upToDate', { at: dateTime(u.checkedAt) })}</p>`;
  else if (u.phase === 'notSetUp') status = html`<p class="row-sub" role="status">${t('updates.notSetUp')}</p>`;
  else if (u.phase === 'error') status = html`<p class="row-sub text-orange" role="status">${t('updates.error', { error: u.error })}</p>`;
  const offer = u.offer && (u.phase === 'available' || installing) ? u.offer : null;
  return html`
    <section class="group" aria-labelledby="set-updates">
      <h2 class="group-title" id="set-updates">${t('settings.updates')}</h2>
      <ul class="list">
        <li class="row">
          <div class="row-text">
            <p class="row-title">${t('updates.thisVersion', { version: APP_VERSION })}</p>
            ${status}
          </div>
          <button class="btn btn-small" data-action="checkUpdates" data-arg="manual" data-key="update-check"
            ${checking || installing ? html`aria-disabled="true"` : ''}>${checking ? t('updates.checkingButton') : t('updates.checkNow')}</button>
        </li>
        ${row(s, 'checkUpdates', 'settings.checkUpdates', 'settings.checkUpdates.sub')}
        ${offer ? html`
          <li class="row row-top update-offer" aria-labelledby="update-offer-title">
            <div class="row-text">
              <p class="row-title" id="update-offer-title">${offer.date
                ? t('updates.available', { version: offer.version, date: offer.date })
                : t('updates.availableNoDate', { version: offer.version })}</p>
              ${noteLines(offer.notes).map((l) => html`<p class="row-sub">${l}</p>`)}
              ${installing ? html`
                <div class="update-progress" role="status">
                  <progress max="100" ${pct === null ? '' : html`value="${String(pct)}"`} aria-label="${t('updates.downloading')}"></progress>
                  <span class="hint">${pct === null ? t('updates.downloading') : t('updates.downloadingPct', { pct: String(pct) })}</span>
                </div>` : ''}
              ${!s.real ? html`<p class="row-sub">${t('updates.preview')}</p>` : ''}
              ${s.real && s.gameMode && !installing ? html`<p class="row-sub text-orange">${t('updates.gameModeFirst')}</p>` : ''}
            </div>
            <button class="btn btn-small btn-primary" data-action="installUpdate" data-key="update-install"
              ${!s.real || busy || s.gameMode ? html`aria-disabled="true"` : ''}>${installing ? t('updates.installingButton') : t('updates.installNow')}</button>
          </li>` : ''}
      </ul>
      <p class="group-note">${t('updates.note')}</p>
      <h3 class="group-title" id="set-news">${t('whatsNew.title')}</h3>
      ${whatsNew()}
    </section>`;
}

/** The parts of Settings. Sample PCs only show in the browser preview. */
const areas: { id: SettingsArea; label: TextKey }[] = [
  { id: 'general', label: 'settings.general' },
  { id: 'safety', label: 'settings.safety' },
  { id: 'history', label: 'settings.history' },
  { id: 'gameMode', label: 'settings.gameMode' },
  { id: 'display', label: 'settings.display' },
  { id: 'updates', label: 'settings.updates' },
  { id: 'sample', label: 'settings.samplePcs' },
  { id: 'pc', label: 'settings.thisPc' },
];

function area(s: AppState, id: SettingsArea): SafeHtml {
  switch (id) {
    case 'general':
      return html`
        <section class="group" aria-labelledby="set-general">
          <h2 class="group-title" id="set-general">${t('settings.general')}</h2>
          <ul class="list">
            ${row(s, 'scanOnLaunch', 'settings.scanOnLaunch', 'settings.scanOnLaunch.sub')}
            ${startupRow(s)}
            ${row(s, 'closeToTray', 'settings.closeToTray', 'settings.closeToTray.sub')}
            ${languageRow(s)}
            <li class="row">
              <div class="row-text"><p class="row-title">${t('settings.guide')}</p><p class="row-sub">${t('settings.guide.sub')}</p></div>
              <button class="btn btn-small" data-action="openHowTo" data-arg="start" data-key="set-howto">${t('settings.guide.button')}</button>
            </li>
          </ul>
        </section>`;
    case 'safety':
      return html`
        <section class="group" aria-labelledby="set-safety">
          <h2 class="group-title" id="set-safety">${t('settings.safety')}</h2>
          <ul class="list">
            ${undoRow(s)}
            ${row(s, 'restorePoint', 'settings.restorePoint', 'settings.restorePoint.sub', false, 'guide.safetyTag')}
            ${row(s, 'applyReminder', 'settings.applyReminder', 'settings.applyReminder.sub')}
            ${recoveryRow(s)}
          </ul>
          <p class="group-note">${t('settings.safety.note')}</p>
          <h3 class="group-title" id="set-download">${t('settings.download.title')}</h3>
          <p class="group-note">${t('settings.download.note')}</p>
          <pre class="mono code-line">${t('settings.download.command')}</pre>
        </section>`;
    case 'history':
      return historyArea(s);
    case 'gameMode':
      return html`
        <section class="group" aria-labelledby="set-gm">
          <h2 class="group-title" id="set-gm">${t('settings.gameMode')}</h2>
          <ul class="list">
            ${row(s, 'gameModeCalmApps', 'settings.calmApps', 'settings.calmApps.sub')}
            ${row(s, 'gameModePowerPlan', 'settings.powerPlan', 'settings.powerPlan.sub')}
            ${row(s, 'gameModeStopWallpaper', 'settings.stopWallpaper', 'settings.stopWallpaper.sub')}
          </ul>
        </section>`;
    case 'display':
      return html`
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
        ${stripGroup(s)}`;
    case 'updates':
      return updatesArea(s);
    case 'sample':
      return html`
        <section class="group" aria-labelledby="set-sample">
          <h2 class="group-title" id="set-sample">${t('settings.samplePcs')}</h2>
          <p class="group-note">${t('settings.samplePcs.note')}</p>
          <ul class="list">
            ${samplePcRow(s, 'desktop', t('settings.sample.desktop'), 'NVIDIA GeForce RTX 3060')}
            ${samplePcRow(s, 'gaming', t('settings.sample.gaming'), 'NVIDIA GeForce RTX 4060 Laptop GPU')}
            ${samplePcRow(s, 'builtin', t('settings.sample.builtin'), t('settings.sample.builtin.sub'))}
            ${samplePcRow(s, 'x3d', t('settings.sample.x3d'), t('settings.sample.x3d.sub'))}
          </ul>
        </section>`;
    case 'pc':
      return html`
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
            ? t('settings.version.real', { name: 'TweakHawk', version: APP_VERSION })
            : t('settings.version.preview', { name: 'TweakHawk', version: APP_VERSION })}</p>
          <div class="report-row">
            <button class="btn" data-action="copyReport" data-key="copy-report" ${s.scan.found.length === 0 ? html`aria-disabled="true"` : ''}>${icon('copy')}<span>${t('settings.copyReport')}</span></button>
            <p class="hint">${t('settings.copyReport.sub')}</p>
          </div>
          ${s.reportText ? html`<label class="report-box"><span class="hint">${t('settings.copyReport.fallback')}</span>
            <textarea readonly rows="10" data-key="report-text">${s.reportText}</textarea></label>` : ''}
        </section>
        ${batteryGroups(s)}
        ${storageSenseGroup(s)}
        ${wakeGroup(s)}`;
  }
}

/**
 * Settings: the parts listed on the left, the one you picked on the right.
 * One part at a time keeps each page short enough to take in at a glance.
 */
export function renderSettings(s: AppState): SafeHtml {
  // History and This PC have their own tabs in the sidebar, so they are not
  // listed again here, and they open under their own heading. That way two
  // tabs are never lit for one page.
  const own = areas.filter((a) => a.id === 'history' || a.id === 'pc');
  const standalone = own.find((a) => a.id === s.settingsArea);
  if (standalone) {
    return html`
      <header class="page-head">
        <div class="head-text"><h1>${t(standalone.label)}</h1></div>
      </header>
      <div class="settings-body is-standalone">${area(s, standalone.id)}</div>`;
  }
  const shown = areas.filter((a) => (a.id !== 'sample' || !s.real) && a.id !== 'history' && a.id !== 'pc');
  const current = shown.some((a) => a.id === s.settingsArea) ? s.settingsArea : 'general';
  return html`
    <header class="page-head">
      <div class="head-text"><h1>${t('settings.title')}</h1></div>
    </header>

    <div class="settings-layout">
      <nav class="subnav" aria-label="${t('settings.title')}">
        <ul>
          ${shown.map((a) => html`
            <li>
              <button class="subnav-item ${a.id === current ? 'is-active' : ''}" data-action="setSettingsArea" data-arg="${a.id}" data-key="area-${a.id}"
                ${a.id === current ? html`aria-current="true"` : ''}>${t(a.label)}</button>
            </li>`)}
        </ul>
      </nav>
      <div class="settings-body">${area(s, current)}</div>
    </div>`;
}
