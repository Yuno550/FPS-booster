// Settings. These are saved on this PC (local storage) but most don't do
// anything yet, since the real features come in the next phase.
import { toggle } from '../components/controls.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Settings } from '../types.js';

type BoolSetting = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function row(s: AppState, key: BoolSetting, title: string, desc: string): SafeHtml {
  return html`
    <li class="setting">
      <div><p class="setting-title" id="set-${key}">${title}</p><p class="small muted">${desc}</p></div>
      ${toggle({ on: s.settings[key], label: title, action: 'toggleSetting', arg: key, key: `set-${key}` })}
    </li>`;
}

export function renderSettings(s: AppState): SafeHtml {
  return html`
    <div class="settings">
      <article class="card">
        <div class="card-head"><h3>General</h3></div>
        <ul class="setting-list">
          ${row(s, 'scanOnLaunch', 'Scan when the app opens', 'Runs the read-only scan each time you open FrameForge.')}
          ${row(s, 'startWithWindows', 'Start with Windows', 'Off by default. One fewer app slowing down your startup.')}
        </ul>
      </article>

      <article class="card">
        <div class="card-head"><h3>Safety</h3></div>
        <ul class="setting-list">
          ${row(s, 'restorePoint', 'Make a restore point before fixes', 'A Windows restore point lets you roll back even if something goes wrong.')}
        </ul>
        <p class="small muted note-line">${icon('shield')}FrameForge never touches BIOS, Windows Defender, Windows Update or services, and never downloads anything.</p>
      </article>

      <article class="card">
        <div class="card-head"><h3>Game mode button</h3></div>
        <ul class="setting-list">
          ${row(s, 'gameModePausesApps', 'Pause background apps', 'Closes launchers and chat apps you picked while Game mode is on.')}
          ${row(s, 'gameModePowerPlan', 'Switch to High performance', 'Uses the faster power plan while Game mode is on, then switches back.')}
        </ul>
      </article>

      <article class="card">
        <div class="card-head"><h3>Display</h3></div>
        <ul class="setting-list">
          <li class="setting">
            <div><p class="setting-title">Temperature unit</p><p class="small muted">Used on the dashboard.</p></div>
            <div class="segmented small-seg" role="group" aria-label="Temperature unit">
              ${(['C', 'F'] as const).map((u) => html`
                <button class="seg ${s.settings.tempUnit === u ? 'is-active' : ''}" aria-pressed="${String(s.settings.tempUnit === u)}"
                  data-action="setTempUnit" data-arg="${u}" data-key="unit-${u}">°${u}</button>`)}
            </div>
          </li>
          ${row(s, 'reduceMotion', 'Reduce motion', 'Turns off the glow pulse and scan animations.')}
        </ul>
      </article>

      <article class="card about">
        <img src="assets/logo.svg" alt="" width="48" height="48"/>
        <div>
          <p class="setting-title">FrameForge 0.1.0 (preview)</p>
          <p class="small muted">All numbers are sample data. The real scan comes from fps-booster.ps1 in a later version.</p>
        </div>
      </article>
    </div>`;
}
