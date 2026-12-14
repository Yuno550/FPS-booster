// GPU presets: three ready-made sets of graphics driver settings.
//   Most fps      = lowest latency, most frames
//   Balanced     = low latency with a frame cap just under the refresh rate
//   Best looks = sharper and no tearing
// The check picks one for your PC. TweakHawk saves your old settings before
// it changes anything, and Undo puts them back.
import { t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { toggle } from '../components/controls.js';
import { previewButton, previewList } from '../components/preview.js';
import { communityGuides } from '../communityGuides.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import { sampleGameHealth } from '../mock.js';
import type { TextKey } from '../i18n/en.js';
import type { AppState, DriverPanel, FixChange, GameHealth, GameProfile, HealthCheck, PanelRow, PlanItem, PresetCard, PresetsInfo } from '../types.js';

/** The card that's open: the one you clicked, else the one that's on, else our pick. */
export function shownPreset(p: PresetsInfo, open: string): PresetCard | undefined {
  return p.presets.find((c) => c.id === open)
    ?? p.presets.find((c) => c.id === p.applied)
    ?? p.presets.find((c) => c.id === p.recommended)
    ?? p.presets[0];
}

function screenText(p: PresetsInfo): string {
  if (p.refreshHz === 0) return t('presets.screen.unread');
  if (p.maxRefreshHz > p.refreshHz + 4) return t('presets.screen.canDo', { now: p.refreshHz, max: p.maxRefreshHz });
  return t('presets.hz', { n: Math.max(p.refreshHz, p.maxRefreshHz) });
}

function summaryRow(p: PresetsInfo): SafeHtml {
  return html`
    <ul class="list list-cols">
      <li class="row">
        ${icon('gpu', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${p.gpu}</p>
          <p class="row-sub">${p.builtIn
            ? (p.features.length > 0 ? t('presets.builtInWith', { features: p.features.join(', ') }) : t('presets.builtIn'))
            : p.features.length > 0 ? t('presets.has', { features: p.features.join(', ') }) : t('presets.noFeatures')}</p>
        </div>
      </li>
      <li class="row">
        ${icon('monitor', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${t('presets.mainScreen')}</p>
          <p class="row-sub">${screenText(p)}</p>
        </div>
      </li>
    </ul>`;
}

function choice(p: PresetsInfo, c: PresetCard, shown: PresetCard): SafeHtml {
  const isOn = p.applied === c.id;
  const isPick = p.recommended === c.id;
  return html`
    <button class="preset ${c.id === shown.id ? 'is-open' : ''}" data-action="openPreset" data-arg="${c.id}" data-key="preset-${c.id}"
      aria-pressed="${String(c.id === shown.id)}">
      <span class="preset-top">
        <span class="preset-name">${c.name}</span>
        <span class="radio" aria-hidden="true"></span>
      </span>
      ${isOn ? html`<span class="tag tag-on">${t('presets.on')}</span>` : isPick ? html`<span class="tag tag-pick">${t('presets.bestForYou')}</span>` : ''}
      <span class="preset-summary">${c.summary}</span>
    </button>`;
}

/** "What will this change?" for a preset: each line it sets, where it goes,
 *  its value now (from the driver panel read, or the screen's rate) and after. */
export function presetChanges(c: PresetCard, p: PresetsInfo, panel: DriverPanel | null): FixChange[] {
  return c.auto.map((i) => {
    const row = i.key ? panel?.rows.find((r) => r.key === i.key) : undefined;
    let now = t('presets.notRead');
    if (row) now = row.supported ? row.nowText : t('presets.notOnCard');
    else if (!i.key && p.refreshHz > 0) now = t('presets.hz', { n: p.refreshHz });
    // The preset line is "144 Hz (now 60 Hz)": only the new value goes on the right.
    const next = i.value.replace(/\s*\(now [^)]*\)$/, '');
    const same = now === next || (row?.supported && row.now !== undefined && row.choices.find((x) => x.id === row.now)?.label === next);
    return { setting: i.label, place: i.place ?? t('presets.yourDriver'), now, new: same ? t('presets.already', { value: next }) : next };
  });
}

function itemRow(i: PlanItem): SafeHtml {
  return html`
    <li class="row row-top plan-item">
      <div class="row-text">
        <p class="row-title">${i.label}</p>
        <p class="row-sub">${i.why}</p>
        <p class="row-meta">${t('presets.source', { source: i.source })}</p>
      </div>
      <span class="plan-value">${i.value}</span>
    </li>`;
}

function presetPreview(s: AppState, p: PresetsInfo, c: PresetCard): SafeHtml {
  const id = `preset-${c.id}`;
  const open = s.openPreview.includes(id);
  return html`${previewButton(id, open)}${open ? previewList(id, presetChanges(c, p, s.driver.panel)) : ''}`;
}

/** The buttons and the one line about them, at the top right of the screen. */
function actionBar(s: AppState, p: PresetsInfo, c: PresetCard): { note: SafeHtml; buttons: SafeHtml } {
  const busy = isBusy(s);
  const isOn = p.applied === c.id;
  const canApply = p.canApply || !s.real;
  // Undo shows whenever there's something to put back, including a preset
  // that only partly took and settings changed in the driver panel.
  const undo = p.applied || p.hasBackup
    ? html`<button class="btn" data-action="undoPreset" data-key="preset-undo" ${busy ? html`aria-disabled="true"` : ''}>
        ${icon('undo')}<span>${s.busy === 'undoPreset' ? t('presets.undoing') : t('presets.undo')}</span></button>`
    : '';
  let note: string;
  if (!canApply) note = t('presets.cantChange');
  else if (isOn) note = t('presets.isOn', { name: c.name });
  else if (!s.real) note = t('presets.previewOnly');
  else note = t('presets.savedFirst');

  return {
    note: html`<p class="hint" id="preset-note">${isOn ? '' : c.auto.length === 1 ? t('presets.changesOne', { name: c.name }) : t('presets.changesMany', { name: c.name, n: c.auto.length })}${note}</p>`,
    buttons: html`
      ${undo}
      ${isOn || !canApply
        ? ''
        : html`<button class="btn btn-primary" data-action="askApply" data-arg="preset:${c.id}" data-key="preset-apply" aria-describedby="preset-note"
            ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'preset' ? t('presets.applying') : t(p.applied ? 'presets.switchTo' : 'presets.apply', { name: c.name })}</button>`}`,
  };
}

export function renderPresets(s: AppState): SafeHtml {
  const p = s.presets;
  if (!p) {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>${t('presets.title')}</h1>
          <p class="lead">${s.scan.phase === 'running'
            ? t('presets.leadChecking')
            : t('presets.leadScanFirst')}</p>
        </div>
        ${s.scan.phase === 'running' ? '' : html`<div class="head-actions"><button class="btn btn-primary" data-action="startScan" data-key="presets-scan">${t('presets.scan')}</button></div>`}
      </header>`;
  }

  const shown = shownPreset(p, s.openPreset);
  if (!shown) return html``;
  const pick = p.presets.find((c) => c.id === p.recommended);
  const bar = actionBar(s, p, shown);
  const on = p.presets.find((c) => c.id === p.applied);

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${t('presets.title')} ${on ? html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>${t('presets.chipOn', { name: on.name })}</span>` : ''}</h1>
        <p class="lead">${pick ? t('presets.suggest', { name: pick.name, reason: p.reason }) : p.reason}</p>
        ${bar.note}
      </div>
      <div class="head-actions">${bar.buttons}</div>
    </header>

    ${p.canApply ? '' : html`
      <div class="callout" role="note">
        ${icon('info')}
        <p>${p.cannotApply}${p.vendor === 'nvidia' || p.vendor === 'amd' ? t('presets.stillInGame') : ''}</p>
        ${p.builtIn ? html`<button class="btn" data-action="go" data-arg="fixes" data-key="presets-fixes">${t('presets.seeFixes')}</button>` : ''}
      </div>`}

    <section class="group" aria-labelledby="pc-title">
      <h2 class="group-title" id="pc-title">${t('presets.forThisPc')}</h2>
      ${summaryRow(p)}
    </section>

    <section class="group" aria-labelledby="pick-title">
      <h2 class="group-title" id="pick-title">${t('presets.pick')}</h2>
      <div class="presets">${p.presets.map((c) => choice(p, c, shown))}</div>
    </section>

    ${shown.auto.length > 0 ? html`
      <section class="group" aria-labelledby="auto-title">
        <h2 class="group-title" id="auto-title">${p.canApply || !s.real ? t('presets.auto') : t('presets.driverSettings')}</h2>
        <p class="group-note">${p.canApply || !s.real
          ? t('presets.autoNote')
          : t('presets.autoSelf')}</p>
        <ul class="list">${shown.auto.map(itemRow)}</ul>
        ${p.canApply || !s.real ? presetPreview(s, p, shown) : ''}
      </section>` : ''}

    ${driverGroup(s, p)}

    ${shown.inGame.length > 0 ? html`
      <section class="group" aria-labelledby="game-title">
        <h2 class="group-title" id="game-title">${t('presets.inGame')}</h2>
        <p class="group-note">${p.builtIn
          ? t('presets.inGameBuiltIn')
          : t('presets.inGameCard')}</p>
        <ul class="list">${shown.inGame.map(itemRow)}</ul>
      </section>` : ''}

    ${profilesGroup(s, p)}

    ${guidesGroup(s)}`;
}

/** In-game settings written by the community (presets/community/). Advice only. */
function guidesGroup(s: AppState): SafeHtml {
  if (communityGuides.length === 0) return html``;
  return html`
    <section class="group" aria-labelledby="guides-title">
      <h2 class="group-title" id="guides-title">${t('presets.guides')}</h2>
      <p class="group-note">${t('presets.guidesNote')}</p>
      <ul class="list">${communityGuides.map((g) => {
        const open = s.openGuide === g.exe;
        return html`
          <li>
            <button class="row row-link" data-action="openGuide" data-arg="${g.exe}" data-key="guide-${g.exe}" aria-expanded="${String(open)}">
              <span class="row-text">
                <span class="row-title">${g.game}</span>
                <span class="row-sub">${t('presets.guideSub', { n: g.settings.length, date: g.updated, author: g.author })}</span>
              </span>
              ${icon('chevron', open ? 'chev chev-open' : 'chev')}
            </button>
          </li>
          ${open ? html`
            ${g.settings.map((x) => html`
              <li class="row row-inset">
                <div class="row-text"><p class="row-title">${x.setting}: ${x.value}</p><p class="row-sub">${x.why}</p></div>
              </li>`)}
            <li class="row row-inset"><div class="row-text"><p class="row-sub">${t('presets.guideSources')} <span class="mono">${g.sources.join('  ')}</span></p></div></li>` : ''}`;
      })}</ul>
    </section>`;
}

/** The program's file name from its full path, for a short row title. */
function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Games Windows runs on the graphics card because TweakHawk said so,
 *  each with a way to put Windows' own choice back. */
function gpuChoiceList(s: AppState): SafeHtml {
  if (s.gpuChoices.length === 0) return html``;
  const busy = isBusy(s);
  return html`
    <p class="group-note" id="gpu-choices-title">${t('presets.gpuChoices')}</p>
    <ul class="list" aria-labelledby="gpu-choices-title">${s.gpuChoices.map((path) => html`
      <li class="row">
        ${icon('gpu', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${fileName(path)}</p>
          <p class="row-meta mono">${path}</p>
        </div>
        <button class="link" data-action="removeGpuChoice" data-arg="${path}" data-key="gpu-rm-${path}" aria-label="${t('presets.putBackChoice', { name: fileName(path) })}"
          ${busy ? html`aria-disabled="true"` : ''}>${t('presets.putBack')}</button>
      </li>`)}
    </ul>`;
}

/** Games TweakHawk added Compatibility flags to, each with Put back, which
 *  takes off only what TweakHawk added. */
function compatChoiceList(s: AppState): SafeHtml {
  if (s.compatChoices.length === 0) return html``;
  const busy = isBusy(s);
  const words = (flags: string[]): string => {
    const parts = [
      flags.includes('DISABLEDXMAXIMIZEDWINDOWEDMODE') ? t('presets.compat.fullscreen') : '',
      flags.includes('HIGHDPIAWARE') ? t('presets.compat.dpi') : '',
    ].filter(Boolean);
    return parts.length === 0 ? t('presets.compat.none') : parts.join(', ');
  };
  return html`
    <p class="group-note" id="compat-choices-title">${t('presets.compatChoices')}</p>
    <ul class="list" aria-labelledby="compat-choices-title">${s.compatChoices.map((c) => html`
      <li class="row">
        ${icon('play', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${fileName(c.path)}</p>
          <p class="row-sub">${words(c.flags)}</p>
          <p class="row-meta mono">${c.path}</p>
        </div>
        <button class="link" data-action="removeCompatChoice" data-arg="${c.path}" data-key="compat-rm-${c.path}" aria-label="${t('presets.putBackCompat', { name: fileName(c.path) })}"
          ${busy ? html`aria-disabled="true"` : ''}>${t('presets.putBack')}</button>
      </li>`)}
    </ul>`;
}

/** The health line shown for a saved game: the backend's in the app, a
 *  sample in preview. null while the app is still reading. */
export function shownGameHealth(s: AppState, g: GameProfile): GameHealth | null {
  if (!s.real) return sampleGameHealth(g, s.activeProfile === g.exe);
  return s.gameHealth?.find((h) => h.exe === g.exe) ?? null;
}

type Tone = 'good' | 'attention' | 'neutral';
const HEALTH: Record<'gameMode' | 'efficiency' | 'compat', Record<string, [TextKey, Tone]>> = {
  gameMode: { on: ['health.on', 'good'], off: ['health.off', 'attention'] },
  efficiency: { normal: ['health.normal', 'good'], eco: ['health.eco', 'attention'], notRunning: ['health.notRunning', 'neutral'] },
  compat: { none: ['health.none', 'good'], flags: ['health.flags', 'attention'] },
};

function healthTag(kind: keyof typeof HEALTH, c: HealthCheck): SafeHtml {
  // Own keys only, so a state like "constructor" can't reach the prototype.
  const [key, tone]: [TextKey, Tone] = Object.hasOwn(HEALTH[kind], c.state) ? HEALTH[kind][c.state] : ['health.unknown', 'neutral'];
  return html`<span class="tag tag-result tag-${tone}" ${c.reason ? html`title="${c.reason}"` : ''}>${t(key)}</span>`;
}

/** Game Mode, Efficiency Mode and compatibility flags for one saved game.
 *  Only shows what Windows says; it has no buttons. */
export function gameHealthLine(s: AppState, g: GameProfile): SafeHtml {
  const h = shownGameHealth(s, g);
  if (!h) {
    const note = s.gameHealthError ? t('health.error', { error: s.gameHealthError }) : t('health.loading');
    return html`<p class="row-note game-health" role="status">${note}</p>`;
  }
  return html`<p class="row-note game-health" aria-label="${t('health.label', { exe: g.exe })}">
    <span>${t('health.gameMode')}</span>${healthTag('gameMode', h.gameMode)}
    <span aria-hidden="true">·</span>
    <span title="${t('health.ecoHint')}">${t('health.efficiency')}</span>${healthTag('efficiency', h.efficiency)}
    <span aria-hidden="true">·</span>
    <span>${t('health.compat')}</span>${healthTag('compat', h.compat)}
    ${h.flags.length > 0 ? html`<span class="mono game-health-flags">${h.flags.join(', ')}</span>` : ''}
  </p>`;
}

/** Game profiles: a preset that turns on by itself while a game runs. */
function profilesGroup(s: AppState, p: PresetsInfo): SafeHtml {
  const name = (id: string): string => p.presets.find((c) => c.id === id)?.name ?? id;
  // Driver presets can't be set on every card (Intel Arc, or no driver API),
  // but the graphics card switch is a Windows setting, so profiles still help.
  const presetsOn = p.canApply || !s.real;
  const what = (g: GameProfile): string => {
    const parts = [
      presetsOn ? name(g.preset) : '',
      g.gameMode ? t('presets.profile.gameMode') : '',
      s.twoGpus && g.graphicsCard ? t('presets.profile.card') : '',
      g.fullscreenOff ? t('presets.profile.fullscreen') : '',
      g.dpiOverride ? t('presets.profile.dpi') : '',
    ].filter(Boolean);
    return parts.length === 0 ? t('presets.profile.nothing') : parts.length === 1 ? parts[0] : t('presets.profile.and', { list: parts.slice(0, -1).join(', '), last: parts[parts.length - 1] });
  };
  return html`
    <section class="group" aria-labelledby="profiles-title">
      <h2 class="group-title" id="profiles-title">${t('presets.profiles')}</h2>
      <p class="group-note">${presetsOn
        ? t('presets.profilesNote')
        : t('presets.profilesNoteNoDriver')}</p>
      ${s.twoGpus ? html`<p class="group-note">${t('presets.twoGpus')}</p>` : ''}
      <p class="group-note">${t('presets.compatNote')}</p>
      ${s.settings.profiles.length > 0 ? html`
        <ul class="list">${s.settings.profiles.map((g) => html`
          <li class="row row-top">
            ${icon('play', 'row-icon')}
            <div class="row-text">
              <p class="row-title">${g.exe}${s.activeProfile === g.exe ? html` <span class="tag tag-on">${t('presets.running')}</span>` : ''}</p>
              <p class="row-sub">${what(g)}</p>
              ${gameHealthLine(s, g)}
            </div>
            <span class="switch-cap"><span aria-hidden="true">${t('presets.capGameMode')}</span>${toggle({ on: g.gameMode, label: t('presets.profileGm', { exe: g.exe }), action: 'toggleProfileGameMode', arg: g.exe, key: `profile-gm-${g.exe}` })}</span>
            ${s.twoGpus ? html`<span class="switch-cap"><span aria-hidden="true">${t('presets.capGpu')}</span>${toggle({ on: g.graphicsCard === true, label: t('presets.profileGpu', { exe: g.exe }), action: 'toggleProfileGpu', arg: g.exe, key: `profile-gpu-${g.exe}` })}</span>` : ''}
            <span class="switch-cap"><span aria-hidden="true">${t('presets.capFullscreen')}</span>${toggle({ on: g.fullscreenOff === true, label: t('presets.profileFullscreen', { exe: g.exe }), action: 'toggleProfileFullscreen', arg: g.exe, key: `profile-fso-${g.exe}` })}</span>
            <span class="switch-cap"><span aria-hidden="true">${t('presets.capDpi')}</span>${toggle({ on: g.dpiOverride === true, label: t('presets.profileDpi', { exe: g.exe }), action: 'toggleProfileDpi', arg: g.exe, key: `profile-dpi-${g.exe}` })}</span>
            <button class="link" data-action="removeProfile" data-arg="${g.exe}" data-key="profile-rm-${g.exe}" aria-label="${t('presets.removeLabel', { exe: g.exe })}">${t('presets.remove')}</button>
          </li>`)}
        </ul>` : ''}
      ${gpuChoiceList(s)}
      ${compatChoiceList(s)}
      ${presetsOn ? html`<div class="pills pills-gap" role="group" aria-label="${t('presets.newPreset')}">
        ${p.presets.map((c) => html`
          <button class="pill ${s.drafts.profilePreset === c.id ? 'is-active' : ''}" aria-pressed="${String(s.drafts.profilePreset === c.id)}"
            data-action="setProfilePreset" data-arg="${c.id}" data-key="profile-preset-${c.id}">${c.name}</button>`)}
      </div>` : ''}
      <div class="field-row">
        <input class="field" type="text" placeholder="${t('presets.gamePlaceholder')}" aria-label="${t('presets.gameLabel')}"
          value="${s.drafts.profileExe}" data-model="profileExe" data-enter="addProfile" data-key="profile-exe" spellcheck="false" autocomplete="off">
        <button class="btn" data-action="addProfile" data-key="profile-add">${t('presets.addProfile')}</button>
      </div>
      ${s.real ? '' : html`<p class="group-note">${t('presets.noWatch')}</p>`}
      ${shareBlock(s, presetsOn ? name : null)}
    </section>`;
}

/** "Copy to share" and "Add shared profiles". Only game file names, presets
 *  and switches go in or out. A paste adds nothing until Add is pressed. */
function shareBlock(s: AppState, presetName: ((id: string) => string) | null): SafeHtml {
  const sh = s.share;
  const preview = sh.preview;
  const mine = new Set(s.settings.profiles.map((g) => g.exe));
  const line = (g: GameProfile): string => {
    const parts = [presetName ? presetName(g.preset) : '', g.gameMode ? t('presets.profile.gameMode') : '', g.graphicsCard ? t('presets.profile.card') : ''].filter(Boolean);
    const what = parts.length === 0 ? t('share.nothing') : parts.join(', ');
    return mine.has(g.exe) ? t('share.replaces', { what }) : t('share.line', { what });
  };
  return html`
    <div class="share-row">
      <button class="btn btn-small" data-action="copyShare" data-key="share-copy"
        ${s.settings.profiles.length === 0 ? html`aria-disabled="true"` : ''}>${icon('copy')}<span>${t('share.copy')}</span></button>
      <button class="btn btn-small" data-action="toggleSharePaste" data-key="share-open" aria-expanded="${String(sh.open)}">${t('share.open')}</button>
    </div>
    <p class="hint">${t('share.privacy')}</p>
    ${sh.text ? html`<label class="share-box"><span class="hint">${t('share.clipboardFailed')}</span>
      <textarea readonly rows="8" data-key="share-text">${sh.text}</textarea></label>` : ''}
    ${sh.open ? html`
      <label class="share-box">
        <span class="hint">${t('share.pasteHint')}</span>
        <textarea rows="6" data-model="sharePaste" data-key="share-paste" spellcheck="false" autocomplete="off">${s.drafts.sharePaste}</textarea>
      </label>
      <div class="share-row">
        <button class="btn btn-small" data-action="previewShare" data-key="share-read">${t('share.read')}</button>
        <button class="link" data-action="toggleSharePaste" data-key="share-close">${t('share.cancel')}</button>
      </div>` : ''}
    ${preview ? html`
      <div class="share-preview" role="group" aria-labelledby="share-preview-title">
        <p class="row-title" id="share-preview-title">${preview.profiles.length === 1 ? t('share.toAddOne') : t('share.toAddMany', { n: preview.profiles.length })}</p>
        <ul class="list">${preview.profiles.map((g) => html`
          <li class="row"><div class="row-text"><p class="row-title">${g.exe}</p><p class="row-sub">${line(g)}</p></div></li>`)}
        </ul>
        ${preview.skipped.length ? html`<p class="group-note">${t('share.leftOut', { list: preview.skipped.join(' ') })}</p>` : ''}
        <div class="share-row">
          <button class="btn btn-small btn-primary" data-action="addShared" data-key="share-add">${preview.profiles.length === 1 ? t('share.addOne') : t('share.addMany', { n: preview.profiles.length })}</button>
          <button class="btn btn-small" data-action="toggleSharePaste" data-key="share-cancel">${t('share.cancel')}</button>
        </div>
      </div>` : ''}`;
}

/** One driver setting: what it does, the value now and the choices. */
function driverRow(s: AppState, r: PanelRow): SafeHtml {
  const busy = isBusy(s);
  const working = s.driver.busyKey === r.key;
  return html`
    <li class="row row-top drv-row" data-key="drv-row-${r.key}">
      <div class="row-text">
        <p class="row-title">${r.label}${r.changed ? html` <span class="tag tag-on">${t('drv.changed')}</span>` : ''}</p>
        <p class="row-sub">${r.why}</p>
        ${r.supported ? html`
          <div class="pills drv-choices" role="group" aria-label="${r.label}">
            ${r.choices.map((c) => {
              const on = r.now === c.id;
              return html`
                <button class="pill ${on ? 'is-active' : ''}" aria-pressed="${String(on)}" data-action="setDriver" data-arg="${r.key}:${c.id}"
                  data-key="drv-${r.key}-${c.id}" ${busy && !on ? html`aria-disabled="true"` : ''}>
                  ${c.label}${c.id === r.suggested ? html`<span class="pill-mark">${t('drv.suggested')}</span>` : ''}
                </button>`;
            })}
          </div>` : ''}
        <p class="row-meta">${working ? t('drv.changing') : t('drv.now', { value: r.nowText })} · ${t('presets.source', { source: r.source })}</p>
      </div>
      ${r.changed ? html`<button class="link" data-action="putBackDriver" data-arg="${r.key}" data-key="drv-back-${r.key}"
        aria-label="${t('drv.putBackLabel', { name: r.label })}" ${busy ? html`aria-disabled="true"` : ''}>${t('presets.putBack')}</button>` : ''}
    </li>`;
}

/** The NVIDIA Control Panel or AMD Software settings, one by one. */
function driverGroup(s: AppState, p: PresetsInfo): SafeHtml {
  if (s.real && !p.canApply) return html``;
  const d = s.driver;
  const panel = d.panel;
  const title = html`<h2 class="group-title" id="drv-title">${panel?.app ? t('drv.oneByOne', { app: panel.app }) : t('drv.title')}</h2>`;
  if (!panel || panel.rows.length === 0) {
    const text = d.phase === 'running' ? t('drv.reading')
      : d.error ? t('drv.cantRead', { error: d.error })
      : panel?.problem ?? '';
    if (!text) return html``;
    return html`<section class="group" aria-labelledby="drv-title">${title}<p class="group-note">${text}</p></section>`;
  }
  const matched = panel.rows.filter((r) => r.supported && r.now === r.suggested).length;
  const shown = panel.rows.filter((r) => r.supported).length;
  return html`
    <section class="group" aria-labelledby="drv-title">
      ${title}
      <p class="group-note">${t('drv.note')}
        ${panel.problem || shown === 0 ? '' : matched === shown ? t('drv.allMatch') : t('drv.someMatch', { matched, shown })}</p>
      ${panel.problem ? html`<div class="callout" role="note">${icon('info')}<p>${panel.problem}</p></div>` : ''}
      ${d.error ? html`<div class="callout" role="note">${icon('info')}<p>${t('drv.cantReadAgain', { error: d.error })}</p></div>` : ''}
      ${s.real ? '' : html`<p class="group-note">${t('drv.previewOnly')}</p>`}
      <ul class="list">${panel.rows.map((r) => driverRow(s, r))}</ul>
    </section>`;
}
