// Settings, laid out like Apple's System Settings: plain groups of rows,
// a label on the left and the control on the right.
// They're saved on this PC (local storage). Most don't do anything yet,
// since the real features come in the next phase.
import { toggle } from '../components/controls.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Settings } from '../types.js';

type BoolSetting = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function row(s: AppState, key: BoolSetting, title: string, desc: string): SafeHtml {
  return html`
    <li class="row">
      <div class="row-text"><p class="row-title">${title}</p><p class="row-sub">${desc}</p></div>
      ${toggle({ on: s.settings[key], label: title, action: 'toggleSetting', arg: key, key: `set-${key}` })}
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
        ${row(s, 'startWithWindows', 'Start with Windows', 'Off by default, so your PC starts faster.')}
      </ul>
    </section>

    <section class="group" aria-labelledby="set-safety">
      <h2 class="group-title" id="set-safety">Safety</h2>
      <ul class="list">
        ${row(s, 'restorePoint', 'Make a restore point first', 'Lets Windows roll back if something goes wrong.')}
      </ul>
      <p class="group-note">FrameForge never touches BIOS, Windows Defender, Windows Update or services, and never downloads anything.</p>
    </section>

    <section class="group" aria-labelledby="set-gm">
      <h2 class="group-title" id="set-gm">Game mode</h2>
      <ul class="list">
        ${row(s, 'gameModePausesApps', 'Pause background apps', 'Launchers and chat apps you pick.')}
        ${row(s, 'gameModePowerPlan', 'Use High performance', 'Switches back when Game mode is off.')}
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
      <p class="group-note">FrameForge 0.1.0 preview. All numbers are sample data for now.</p>
    </section>`;
}
