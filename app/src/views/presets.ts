// GPU presets: three ready-made sets of graphics driver settings.
//   Max FPS      = lowest latency, most frames
//   Balanced     = low latency with a frame cap just under the refresh rate
//   Best Quality = sharper and no tearing
// The check picks one for your PC. FrameForge saves your old settings before
// it changes anything, and Undo puts them back.
import { toggle } from '../components/controls.js';
import { previewButton, previewList } from '../components/preview.js';
import { communityGuides } from '../communityGuides.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, DriverPanel, FixChange, GameProfile, PanelRow, PlanItem, PresetCard, PresetsInfo } from '../types.js';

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
    <ul class="list list-cols">
      <li class="row">
        ${icon('gpu', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${p.gpu}</p>
          <p class="row-sub">${p.builtIn
            ? (p.features.length > 0 ? `Built-in graphics with ${p.features.join(', ')}` : 'Built-in graphics, no separate card')
            : p.features.length > 0 ? `Has ${p.features.join(', ')}` : 'No latency features found for this card'}</p>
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
        <span class="radio" aria-hidden="true"></span>
      </span>
      ${isOn ? html`<span class="tag tag-on">On</span>` : isPick ? html`<span class="tag tag-pick">Best for you</span>` : ''}
      <span class="preset-summary">${c.summary}</span>
    </button>`;
}

/** "What will this change?" for a preset: each line it sets, where it goes,
 *  its value now (from the driver panel read, or the screen's rate) and after. */
export function presetChanges(c: PresetCard, p: PresetsInfo, panel: DriverPanel | null): FixChange[] {
  return c.auto.map((i) => {
    const row = i.key ? panel?.rows.find((r) => r.key === i.key) : undefined;
    let now = 'Not read yet';
    if (row) now = row.supported ? row.nowText : 'Not on this card or driver';
    else if (!i.key && p.refreshHz > 0) now = `${p.refreshHz} Hz`;
    // The preset line is "144 Hz (now 60 Hz)": only the new value goes on the right.
    const next = i.value.replace(/\s*\(now [^)]*\)$/, '');
    const same = now === next || (row?.supported && row.now !== undefined && row.choices.find((x) => x.id === row.now)?.label === next);
    return { setting: i.label, place: i.place ?? 'Your graphics driver', now, new: same ? `${next} (already)` : next };
  });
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

function presetPreview(s: AppState, p: PresetsInfo, c: PresetCard): SafeHtml {
  const id = `preset-${c.id}`;
  const open = s.openPreview.includes(id);
  return html`${previewButton(id, open)}${open ? previewList(id, presetChanges(c, p, s.driver.panel)) : ''}`;
}

/** The buttons and the one line about them, at the top right of the screen. */
function actionBar(s: AppState, p: PresetsInfo, c: PresetCard): { note: SafeHtml; buttons: SafeHtml } {
  const busy = s.busy !== null || s.scan.phase === 'running';
  const isOn = p.applied === c.id;
  const canApply = p.canApply || !s.real;
  // Undo shows whenever there's something to put back, including a preset
  // that only partly took and settings changed in the driver panel.
  const undo = p.applied || p.hasBackup
    ? html`<button class="btn" data-action="undoPreset" data-key="preset-undo" ${busy ? html`aria-disabled="true"` : ''}>
        ${icon('undo')}<span>${s.busy === 'undoPreset' ? 'Undoing…' : 'Undo preset'}</span></button>`
    : '';
  let note: string;
  if (!canApply) note = 'FrameForge can\'t change these driver settings on this PC.';
  else if (isOn) note = `${c.name} is on. Undo puts back your settings from before any preset.`;
  else if (!s.real) note = 'Preview only. Nothing changes on this computer.';
  else note = 'Your current settings are saved first, so Undo can put them back.';

  return {
    note: html`<p class="hint" id="preset-note">${isOn ? '' : `${c.name} changes ${c.auto.length} ${c.auto.length === 1 ? 'setting' : 'settings'} for you. `}${note}</p>`,
    buttons: html`
      ${undo}
      ${isOn || !canApply
        ? ''
        : html`<button class="btn btn-primary" data-action="applyPreset" data-arg="${c.id}" data-key="preset-apply" aria-describedby="preset-note"
            ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'preset' ? 'Applying…' : p.applied ? `Switch to ${c.name}` : `Apply ${c.name}`}</button>`}`,
  };
}

export function renderPresets(s: AppState): SafeHtml {
  const p = s.presets;
  if (!p) {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>GPU presets</h1>
          <p class="lead">${s.scan.phase === 'running'
            ? 'Checking your PC. Presets for your graphics card show up when it finishes.'
            : 'Check your PC first, so FrameForge knows your graphics card and screen.'}</p>
        </div>
        ${s.scan.phase === 'running' ? '' : html`<div class="head-actions"><button class="btn btn-primary" data-action="startScan" data-key="presets-scan">Check my PC</button></div>`}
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
        <h1>GPU presets ${on ? html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>${on.name} is on</span>` : ''}</h1>
        <p class="lead">${pick ? `We suggest ${pick.name}. ${p.reason}` : p.reason}</p>
        ${bar.note}
      </div>
      <div class="head-actions">${bar.buttons}</div>
    </header>

    ${p.canApply ? '' : html`
      <div class="callout" role="note">
        ${icon('info')}
        <p>${p.cannotApply}${p.vendor === 'nvidia' || p.vendor === 'amd' ? ' You can still set the in-game options below.' : ''}</p>
        ${p.builtIn ? html`<button class="btn" data-action="go" data-arg="fixes" data-key="presets-fixes">See fixes</button>` : ''}
      </div>`}

    <section class="group" aria-labelledby="pc-title">
      <h2 class="group-title" id="pc-title">For this PC</h2>
      ${summaryRow(p)}
    </section>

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
        ${p.canApply || !s.real ? presetPreview(s, p, shown) : ''}
      </section>` : ''}

    ${driverGroup(s, p)}

    ${shown.inGame.length > 0 ? html`
      <section class="group" aria-labelledby="game-title">
        <h2 class="group-title" id="game-title">Set these in each game</h2>
        <p class="group-note">${p.builtIn
          ? "Only the game can change these. On built-in graphics they make the biggest difference to fps."
          : "Only the game can change these, so they're up to you. They make the biggest difference to latency."}</p>
        <ul class="list">${shown.inGame.map(itemRow)}</ul>
      </section>` : ''}

    ${p.canApply || !s.real || s.twoGpus || s.gpuChoices.length > 0 ? profilesGroup(s, p) : ''}

    ${guidesGroup(s)}`;
}

/** In-game settings written by the community (presets/community/). Advice only. */
function guidesGroup(s: AppState): SafeHtml {
  if (communityGuides.length === 0) return html``;
  return html`
    <section class="group" aria-labelledby="guides-title">
      <h2 class="group-title" id="guides-title">Game guides</h2>
      <p class="group-note">In-game settings written by FrameForge users, each with its sources. Set them in the game yourself.</p>
      <ul class="list">${communityGuides.map((g) => {
        const open = s.openGuide === g.exe;
        return html`
          <li>
            <button class="row row-link" data-action="openGuide" data-arg="${g.exe}" data-key="guide-${g.exe}" aria-expanded="${String(open)}">
              <span class="row-text">
                <span class="row-title">${g.game}</span>
                <span class="row-sub">${g.settings.length} settings · checked ${g.updated} by ${g.author}</span>
              </span>
              ${icon('chevron', open ? 'chev chev-open' : 'chev')}
            </button>
          </li>
          ${open ? html`
            ${g.settings.map((x) => html`
              <li class="row row-inset">
                <div class="row-text"><p class="row-title">${x.setting}: ${x.value}</p><p class="row-sub">${x.why}</p></div>
              </li>`)}
            <li class="row row-inset"><div class="row-text"><p class="row-sub">Sources: <span class="mono">${g.sources.join('  ')}</span></p></div></li>` : ''}`;
      })}</ul>
    </section>`;
}

/** Game profiles: a preset that turns on by itself while a game runs. */
/** The program's file name from its full path, for a short row title. */
function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Games Windows runs on the graphics card because FrameForge said so,
 *  each with a way to put Windows' own choice back. */
function gpuChoiceList(s: AppState): SafeHtml {
  if (s.gpuChoices.length === 0) return html``;
  const busy = s.busy !== null;
  return html`
    <p class="group-note" id="gpu-choices-title">Set to use the graphics card (High performance in Windows' graphics settings):</p>
    <ul class="list" aria-labelledby="gpu-choices-title">${s.gpuChoices.map((path) => html`
      <li class="row">
        ${icon('gpu', 'row-icon')}
        <div class="row-text">
          <p class="row-title">${fileName(path)}</p>
          <p class="row-meta mono">${path}</p>
        </div>
        <button class="link" data-action="removeGpuChoice" data-arg="${path}" data-key="gpu-rm-${path}" aria-label="Put back Windows' own choice for ${fileName(path)}"
          ${busy ? html`aria-disabled="true"` : ''}>Put back</button>
      </li>`)}
    </ul>`;
}

function profilesGroup(s: AppState, p: PresetsInfo): SafeHtml {
  const name = (id: string): string => p.presets.find((c) => c.id === id)?.name ?? id;
  // Driver presets can't be set on every card (Intel Arc, or no driver API),
  // but the graphics card switch is a Windows setting, so profiles still help.
  const presetsOn = p.canApply || !s.real;
  const what = (g: GameProfile): string => {
    const parts = [presetsOn ? name(g.preset) : '', g.gameMode ? 'Game mode' : '', s.twoGpus && g.graphicsCard ? 'the graphics card' : ''].filter(Boolean);
    return parts.length === 0 ? 'Nothing switched on yet' : parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
  };
  return html`
    <section class="group" aria-labelledby="profiles-title">
      <h2 class="group-title" id="profiles-title">Game profiles</h2>
      <p class="group-note">${presetsOn
        ? 'Turns a preset on when the game starts and puts your settings back when it closes. FrameForge has to be open, and it checks every 5 seconds.'
        : 'FrameForge can\'t change this card\'s driver settings, but a profile can still turn on Game mode and make Windows run the game on the graphics card. FrameForge has to be open, and it checks every 5 seconds.'}</p>
      ${s.twoGpus ? html`<p class="group-note">This PC has built-in graphics and a graphics card. Windows sometimes runs a game on the slower built-in one. Turn on the second switch and FrameForge tells Windows to use the card for that game, from its next start. Undo all changes puts it back.</p>` : ''}
      ${s.settings.profiles.length > 0 ? html`
        <ul class="list">${s.settings.profiles.map((g) => html`
          <li class="row">
            ${icon('play', 'row-icon')}
            <div class="row-text">
              <p class="row-title">${g.exe}${s.activeProfile === g.exe ? html` <span class="tag tag-on">Running</span>` : ''}</p>
              <p class="row-sub">${what(g)}</p>
            </div>
            ${toggle({ on: g.gameMode, label: `Also turn on Game mode for ${g.exe}`, action: 'toggleProfileGameMode', arg: g.exe, key: `profile-gm-${g.exe}` })}
            ${s.twoGpus ? toggle({ on: g.graphicsCard === true, label: `Make ${g.exe} use the graphics card`, action: 'toggleProfileGpu', arg: g.exe, key: `profile-gpu-${g.exe}` }) : ''}
            <button class="link" data-action="removeProfile" data-arg="${g.exe}" data-key="profile-rm-${g.exe}" aria-label="Remove ${g.exe}">Remove</button>
          </li>`)}
        </ul>` : ''}
      ${gpuChoiceList(s)}
      ${presetsOn ? html`<div class="pills pills-gap" role="group" aria-label="Preset for the new profile">
        ${p.presets.map((c) => html`
          <button class="pill ${s.drafts.profilePreset === c.id ? 'is-active' : ''}" aria-pressed="${String(s.drafts.profilePreset === c.id)}"
            data-action="setProfilePreset" data-arg="${c.id}" data-key="profile-preset-${c.id}">${c.name}</button>`)}
      </div>` : ''}
      <div class="field-row">
        <input class="field" type="text" placeholder="Game file name, like cs2.exe" aria-label="Game file name"
          value="${s.drafts.profileExe}" data-model="profileExe" data-enter="addProfile" data-key="profile-exe" spellcheck="false" autocomplete="off">
        <button class="btn" data-action="addProfile" data-key="profile-add">Add profile</button>
      </div>
      ${s.real ? '' : html`<p class="group-note">In this preview no games are watched.</p>`}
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
    const parts = [presetName ? presetName(g.preset) : '', g.gameMode ? 'Game mode' : '', g.graphicsCard ? 'the graphics card' : ''].filter(Boolean);
    const what = parts.length === 0 ? 'nothing switched on' : parts.join(', ');
    return mine.has(g.exe) ? `${what}. Replaces your profile for this game.` : `${what}.`;
  };
  return html`
    <div class="share-row">
      <button class="btn btn-small" data-action="copyShare" data-key="share-copy"
        ${s.settings.profiles.length === 0 ? html`aria-disabled="true"` : ''}>${icon('copy')}<span>Copy to share</span></button>
      <button class="btn btn-small" data-action="toggleSharePaste" data-key="share-open" aria-expanded="${String(sh.open)}">Add shared profiles</button>
    </div>
    <p class="hint">Shared text holds only game file names, presets and switches. No folders, PC names or anything about you.</p>
    ${sh.text ? html`<label class="share-box"><span class="hint">The clipboard didn't take it. Select this text and copy it yourself:</span>
      <textarea readonly rows="8" data-key="share-text">${sh.text}</textarea></label>` : ''}
    ${sh.open ? html`
      <label class="share-box">
        <span class="hint">Paste profiles someone copied with Copy to share. You see them before anything is added.</span>
        <textarea rows="6" data-model="sharePaste" data-key="share-paste" spellcheck="false" autocomplete="off">${s.drafts.sharePaste}</textarea>
      </label>
      <div class="share-row">
        <button class="btn btn-small" data-action="previewShare" data-key="share-read">Read profiles</button>
        <button class="link" data-action="toggleSharePaste" data-key="share-close">Cancel</button>
      </div>` : ''}
    ${preview ? html`
      <div class="share-preview" role="group" aria-labelledby="share-preview-title">
        <p class="row-title" id="share-preview-title">${preview.profiles.length} shared ${preview.profiles.length === 1 ? 'profile' : 'profiles'} to add</p>
        <ul class="list">${preview.profiles.map((g) => html`
          <li class="row"><div class="row-text"><p class="row-title">${g.exe}</p><p class="row-sub">${line(g)}</p></div></li>`)}
        </ul>
        ${preview.skipped.length ? html`<p class="group-note">Left out: ${preview.skipped.join(' ')}</p>` : ''}
        <div class="share-row">
          <button class="btn btn-small btn-primary" data-action="addShared" data-key="share-add">Add ${preview.profiles.length === 1 ? 'this profile' : `these ${preview.profiles.length}`}</button>
          <button class="btn btn-small" data-action="toggleSharePaste" data-key="share-cancel">Cancel</button>
        </div>
      </div>` : ''}`;
}

/** One driver setting: what it does, the value now and the choices. */
function driverRow(s: AppState, r: PanelRow): SafeHtml {
  const busy = s.busy !== null || s.scan.phase === 'running';
  const working = s.driver.busyKey === r.key;
  return html`
    <li class="row row-top drv-row" data-key="drv-row-${r.key}">
      <div class="row-text">
        <p class="row-title">${r.label}${r.changed ? html` <span class="tag tag-on">Changed</span>` : ''}</p>
        <p class="row-sub">${r.why}</p>
        ${r.supported ? html`
          <div class="pills drv-choices" role="group" aria-label="${r.label}">
            ${r.choices.map((c) => {
              const on = r.now === c.id;
              return html`
                <button class="pill ${on ? 'is-active' : ''}" aria-pressed="${String(on)}" data-action="setDriver" data-arg="${r.key}:${c.id}"
                  data-key="drv-${r.key}-${c.id}" ${busy && !on ? html`aria-disabled="true"` : ''}>
                  ${c.label}${c.id === r.suggested ? html`<span class="pill-mark">Suggested</span>` : ''}
                </button>`;
            })}
          </div>` : ''}
        <p class="row-meta">${working ? 'Changing it…' : `Now: ${r.nowText}`} · Source: ${r.source}</p>
      </div>
      ${r.changed ? html`<button class="link" data-action="putBackDriver" data-arg="${r.key}" data-key="drv-back-${r.key}"
        aria-label="Put ${r.label} back how it was" ${busy ? html`aria-disabled="true"` : ''}>Put back</button>` : ''}
    </li>`;
}

/** The NVIDIA Control Panel or AMD Software settings, one by one. */
function driverGroup(s: AppState, p: PresetsInfo): SafeHtml {
  if (s.real && !p.canApply) return html``;
  const d = s.driver;
  const panel = d.panel;
  const title = html`<h2 class="group-title" id="drv-title">${panel?.app ? `${panel.app}, one by one` : 'Driver settings, one by one'}</h2>`;
  if (!panel || panel.rows.length === 0) {
    const text = d.phase === 'running' ? 'Reading your driver settings…'
      : d.error ? `FrameForge couldn't read them: ${d.error}`
      : panel?.problem ?? '';
    if (!text) return html``;
    return html`<section class="group" aria-labelledby="drv-title">${title}<p class="group-note">${text}</p></section>`;
  }
  const matched = panel.rows.filter((r) => r.supported && r.now === r.suggested).length;
  const shown = panel.rows.filter((r) => r.supported).length;
  return html`
    <section class="group" aria-labelledby="drv-title">
      ${title}
      <p class="group-note">The settings that matter most for fps, as your driver has them now. Pick a choice to change one. The old value is saved first, and Put back or Undo restores it.
        ${panel.problem || shown === 0 ? '' : matched === shown ? 'Every one already matches what FrameForge suggests.' : `${matched} of ${shown} match what FrameForge suggests.`}</p>
      ${panel.problem ? html`<div class="callout" role="note">${icon('info')}<p>${panel.problem}</p></div>` : ''}
      ${d.error ? html`<div class="callout" role="note">${icon('info')}<p>FrameForge couldn't read them again: ${d.error}</p></div>` : ''}
      ${s.real ? '' : html`<p class="group-note">Preview only. Picking a choice changes nothing on this computer.</p>`}
      <ul class="list">${panel.rows.map((r) => driverRow(s, r))}</ul>
    </section>`;
}
