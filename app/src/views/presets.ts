// GPU presets: three ready-made sets of graphics driver settings.
//   Max FPS      = lowest latency, most frames
//   Balanced     = low latency with a frame cap just under the refresh rate
//   Best Quality = sharper and no tearing
// The check picks one for your PC. FrameForge saves your old settings before
// it changes anything, and Undo puts them back.
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, PlanItem, PresetCard, PresetsInfo } from '../types.js';

/** The card that's open: the one you clicked, else the one that's on, else our pick. */
export function shownPreset(p: PresetsInfo, open: string): PresetCard | undefined {
  return p.presets.find((c) => c.id === open)
    ?? p.presets.find((c) => c.id === p.applied)
    ?? p.presets.find((c) => c.id === p.recommended)
    ?? p.presets[0];
}

function screenText(p: PresetsInfo): string {
  if (p.refreshHz === 0) return "Couldn't read your screen";
  if (p.maxRefreshHz > p.refreshHz + 4) return `${p.refreshHz} Hz now, can do ${p.maxRefreshHz} Hz`;
  return `${Math.max(p.refreshHz, p.maxRefreshHz)} Hz`;
}

function summaryRow(p: PresetsInfo): SafeHtml {
  return html`
    <ul class="list">
      <li class="row">
        ${icon('gpu', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${p.gpu}</p>
          <p class="row-sub">${p.features.length > 0 ? `Has ${p.features.join(', ')}` : 'No latency features found for this card'}</p>
        </div>
      </li>
      <li class="row">
        ${icon('monitor', 'row-icon')}
        <div class="row-text">
          <p class="row-title">Main screen</p>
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
        ${isOn ? html`<span class="tag tag-on">On</span>` : isPick ? html`<span class="tag tag-pick">Best for you</span>` : ''}
      </span>
      <span class="preset-summary">${c.summary}</span>
    </button>`;
}

function itemRow(i: PlanItem): SafeHtml {
  return html`
    <li class="row row-top plan-item">
      <div class="row-text">
        <p class="row-title">${i.label}</p>
        <p class="row-sub">${i.why}</p>
        <p class="row-meta">Source: ${i.source}</p>
      </div>
      <span class="plan-value">${i.value}</span>
    </li>`;
}

function actionBar(s: AppState, p: PresetsInfo, c: PresetCard): SafeHtml {
  const busy = s.busy !== null || s.scan.phase === 'running';
  const isOn = p.applied === c.id;
  const canApply = p.canApply || !s.real;
  const undo = p.applied
    ? html`<button class="btn" data-action="undoPreset" data-key="preset-undo" ${busy ? html`aria-disabled="true"` : ''}>
        ${icon('undo')}<span>${s.busy === 'undoPreset' ? 'Undoing…' : 'Undo preset'}</span></button>`
    : '';
  let note: string;
  if (!canApply) note = 'FrameForge can\'t change these driver settings on this PC.';
  else if (isOn) note = `${c.name} is on. Undo puts back your settings from before any preset.`;
  else if (!s.real) note = 'Preview only. Nothing changes on this computer.';
  else note = 'Your current settings are saved first, so Undo can put them back.';

  return html`
    <div class="apply-bar">
      <div>
        <p class="apply-count">${isOn ? `${c.name} is on` : `Changes ${c.auto.length} ${c.auto.length === 1 ? 'setting' : 'settings'} for you`}</p>
        <p class="hint" id="preset-note">${note}</p>
      </div>
      <div class="actions">
        ${undo}
        ${isOn || !canApply
          ? ''
          : html`<button class="btn btn-primary" data-action="applyPreset" data-arg="${c.id}" data-key="preset-apply" aria-describedby="preset-note"
              ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'preset' ? 'Applying…' : p.applied ? `Switch to ${c.name}` : `Apply ${c.name}`}</button>`}
      </div>
    </div>`;
}

export function renderPresets(s: AppState): SafeHtml {
  const p = s.presets;
  if (!p) {
    return html`
      <header class="page-head">
        <h1>GPU presets</h1>
        <p class="lead">${s.scan.phase === 'running'
          ? 'Checking your PC. Presets for your graphics card show up when it finishes.'
          : 'Check your PC first, so FrameForge knows your graphics card and screen.'}</p>
      </header>
      ${s.scan.phase === 'running' ? '' : html`<button class="btn btn-primary" data-action="startScan" data-key="presets-scan">Check my PC</button>`}`;
  }

  const shown = shownPreset(p, s.openPreset);
  if (!shown) return html``;
  const pick = p.presets.find((c) => c.id === p.recommended);

  return html`
    <header class="page-head">
      <h1>GPU presets</h1>
      <p class="lead">${pick ? `We suggest ${pick.name}. ${p.reason}` : p.reason}</p>
    </header>

    ${p.canApply ? '' : html`
      <div class="callout" role="note">
        ${icon('info')}
        <p>${p.cannotApply} You can still set the in-game options below.</p>
      </div>`}

    <section class="group" aria-label="Your graphics card and screen">${summaryRow(p)}</section>

    <section class="group" aria-labelledby="pick-title">
      <h2 class="group-title" id="pick-title">Pick a preset</h2>
      <div class="presets">${p.presets.map((c) => choice(p, c, shown))}</div>
    </section>

    ${shown.auto.length > 0 ? html`
      <section class="group" aria-labelledby="auto-title">
        <h2 class="group-title" id="auto-title">${p.canApply || !s.real ? 'FrameForge sets these for you' : 'Driver settings'}</h2>
        <p class="group-note">${p.canApply || !s.real
          ? 'Changed in your graphics driver and Windows. Undo puts every one back.'
          : 'Set these yourself in your graphics app if you want them.'}</p>
        <ul class="list">${shown.auto.map(itemRow)}</ul>
      </section>` : ''}

    ${shown.inGame.length > 0 ? html`
      <section class="group" aria-labelledby="game-title">
        <h2 class="group-title" id="game-title">Set these in each game</h2>
        <p class="group-note">Only the game can change these, so they're up to you. They make the biggest difference to latency.</p>
        <ul class="list">${shown.inGame.map(itemRow)}</ul>
      </section>` : ''}

    ${actionBar(s, p, shown)}`;
}
