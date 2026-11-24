// Settings, laid out like Apple's System Settings: plain groups of rows,
// a label on the left and the control on the right.
// They're saved on this PC (local storage). Rows for features that aren't
// built yet say so, and their switch is off and locked.
import { toggle } from '../components/controls.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Settings } from '../types.js';

type BoolSetting = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function row(s: AppState, key: BoolSetting, title: string, desc: string, notBuilt = false): SafeHtml {
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${title}</p><p class="row-sub">${notBuilt ? `${desc} Not built yet.` : desc}</p></div>
      ${toggle({ on: notBuilt ? false : s.settings[key], label: title, action: 'toggleSetting', arg: key, key: `set-${key}`, disabled: notBuilt })}
    </li>`;
}

function undoRow(s: AppState): SafeHtml {
  const busy = s.busy === 'undo';
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">Undo all changes</p>
        <p class="row-sub" id="undo-note">${s.real
          ? 'Puts back every setting FrameForge changed, GPU presets included, from the backup it saved first.'
          : 'Works in the Windows app. This preview never changes anything.'}</p>
      </div>
      <button class="btn btn-small" data-action="undoAll" data-key="undo" aria-describedby="undo-note"
        ${!s.real || s.busy !== null ? html`aria-disabled="true"` : ''}>${busy ? 'Undoing…' : 'Undo all'}</button>
    </li>`;
}

function info(label: string, value: string): SafeHtml {
  return html`<li class="row"><div class="row-text"><p class="row-title">${label}</p></div><p class="row-value muted">${value}</p></li>`;
}

export function renderSettings(s: AppState): SafeHtml {
  return html`
    <header class="page-head">
      <h1>Settings</h1>
    </header>

    <section class="group" aria-labelledby="set-general">
      <h2 class="group-title" id="set-general">General</h2>
      <ul class="list">
        ${row(s, 'scanOnLaunch', 'Check my PC when the app opens', 'Only reads settings. Changes nothing.')}
        ${row(s, 'startWithWindows', 'Start with Windows', 'Off by default, so your PC starts faster.', true)}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-safety">
      <h2 class="group-title" id="set-safety">Safety</h2>
      <ul class="list">
        ${undoRow(s)}
        ${row(s, 'restorePoint', 'Make a restore point first', 'Lets Windows roll back if something goes wrong.', true)}
      </ul>
      <p class="group-note">FrameForge never touches BIOS, Windows Defender, Windows Update or services, and never downloads anything.</p>
    </section>

    <section class="group" aria-labelledby="set-gm">
      <h2 class="group-title" id="set-gm">Game mode</h2>
      <ul class="list">
        ${row(s, 'gameModePausesApps', 'Pause background apps', 'Launchers and chat apps you pick.', true)}
        ${row(s, 'gameModePowerPlan', 'Use the fastest power plan', 'Switches back when Game mode is off.')}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-display">
      <h2 class="group-title" id="set-display">Display</h2>
      <ul class="list">
        <li class="row">
          <div class="row-text"><p class="row-title">Temperature</p></div>
          <div class="segmented" role="group" aria-label="Temperature unit">
            ${(['C', 'F'] as const).map((u) => html`
              <button class="seg ${s.settings.tempUnit === u ? 'is-active' : ''}" aria-pressed="${String(s.settings.tempUnit === u)}"
                data-action="setTempUnit" data-arg="${u}" data-key="unit-${u}">°${u}</button>`)}
          </div>
        </li>
        ${row(s, 'reduceMotion', 'Reduce motion', 'Turns off animations.')}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-pc">
      <h2 class="group-title" id="set-pc">This PC</h2>
      <ul class="list">
        ${info('Name', s.pc.name)}
        ${info('Windows', s.pc.os)}
        ${info('Processor', s.pc.cpu)}
        ${info('Graphics', s.pc.gpu)}
        ${info('Memory', s.pc.ram)}
        ${info('Storage', s.pc.storage)}
      </ul>
      <p class="group-note">${s.real
        ? 'FrameForge 0.1.0. Read from this PC at the last check.'
        : 'FrameForge 0.1.0 preview. All numbers are sample data.'}</p>
    </section>`;
}
