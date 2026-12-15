// The Battery health card on This PC: what the battery holds when full now
// against what it held new, its charge cycles, and the power plan's four
// screen and sleep timeouts. Only shows what the Rust side read
// (core/src/battery.rs); a value Windows didn't give is "Couldn't verify",
// and a desktop says "No battery" instead of showing errors.
import { LOCALE, t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, BatteryCard } from '../types.js';

/** "Never", "45 seconds", "1 minute", "10 minutes", "2 hours", "1 hour 30 minutes". */
export function timeoutText(seconds: number | null): string {
  if (seconds === null) return t('battery.unknown');
  if (seconds === 0) return t('duration.never');
  if (seconds % 60 !== 0) return t('duration.seconds', { n: seconds });
  const minutes = seconds / 60;
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  const mText = m === 1 ? t('duration.minute') : t('duration.minutes', { n: m });
  if (h === 0) return mText;
  const hText = h === 1 ? t('duration.hour') : t('duration.hours', { n: h });
  return m === 0 ? hText : t('duration.hoursMinutes', { h: hText, m: mText });
}

function mwh(v: number | null): string {
  return v === null ? t('battery.unknown') : t('battery.mwh', { n: v.toLocaleString(LOCALE) });
}

function line(label: TextKey, value: string): SafeHtml {
  return html`<li class="row"><div class="row-text"><p class="row-title">${t(label)}</p></div><p class="row-value muted">${value}</p></li>`;
}

/** Sample cards for the preview: the gaming laptop has a worn battery whose
 *  screen never turns off on battery; the other sample PCs are desktops. */
export function sampleBattery(samplePc: string): BatteryCard {
  if (samplePc === 'gaming') {
    return {
      present: true,
      designMwh: 80_000,
      fullMwh: 68_400,
      healthPercent: 86,
      cycles: 212,
      timeouts: { screenOnBattery: 900, screenPluggedIn: 0, sleepOnBattery: 1800, sleepPluggedIn: 0 },
      screenOff: 'offer',
      error: null,
    };
  }
  return {
    present: false,
    designMwh: null,
    fullMwh: null,
    healthPercent: null,
    cycles: null,
    timeouts: { screenOnBattery: null, screenPluggedIn: 600, sleepOnBattery: null, sleepPluggedIn: 1800 },
    screenOff: 'noBattery',
    error: null,
  };
}

/** The card on show: the real one in the app, the sample PC's in the preview. */
function shownBattery(s: AppState): BatteryCard | null {
  return s.real ? s.battery : sampleBattery(s.samplePc);
}

/** The Battery health group and the timeouts group, for This PC. */
export function batteryGroups(s: AppState): SafeHtml {
  const card = shownBattery(s);
  if (!card) {
    return html`
      <section class="group" aria-labelledby="set-battery">
        <h2 class="group-title" id="set-battery">${t('battery.group')}</h2>
        ${s.batteryError
          ? html`<p class="callout" role="status">${icon('warn')}<span>${t('battery.error', { error: s.batteryError })}</span></p>`
          : html`<p class="group-note" role="status">${t('battery.loading')}</p>`}
      </section>`;
  }
  const to = card.timeouts;
  const health = card.present
    ? html`
      <p class="group-note">${t('battery.note')}</p>
      ${card.error ? html`<p class="callout" role="status">${icon('warn')}<span>${t('battery.error', { error: card.error })}</span></p>` : ''}
      <ul class="list">
        ${line('battery.health', card.healthPercent === null ? t('battery.unknown') : t('battery.percent', { n: card.healthPercent }))}
        ${line('battery.full', mwh(card.fullMwh))}
        ${line('battery.design', mwh(card.designMwh))}
        ${line('battery.cycles', card.cycles === null ? t('battery.unknown') : card.cycles.toLocaleString(LOCALE))}
      </ul>`
    : html`<p class="group-note">${t('battery.none')}</p>`;
  // A desktop has no on-battery values: only the plugged-in ones show.
  const rows = card.present
    ? [
        line('battery.screenOnBattery', timeoutText(to.screenOnBattery)),
        line('battery.screenPluggedIn', timeoutText(to.screenPluggedIn)),
        line('battery.sleepOnBattery', timeoutText(to.sleepOnBattery)),
        line('battery.sleepPluggedIn', timeoutText(to.sleepPluggedIn)),
      ]
    : [line('battery.screenPluggedIn', timeoutText(to.screenPluggedIn)), line('battery.sleepPluggedIn', timeoutText(to.sleepPluggedIn))];
  return html`
    <section class="group" aria-labelledby="set-battery">
      <h2 class="group-title" id="set-battery">${t('battery.group')}</h2>
      ${health}
    </section>
    <section class="group" aria-labelledby="set-timeouts">
      <h2 class="group-title" id="set-timeouts">${t('battery.timeouts')}</h2>
      <p class="group-note">${t('battery.timeouts.note')}</p>
      <ul class="list">${rows}</ul>
      <p class="settings-link"><button class="btn btn-small" data-action="openSettings" data-arg="powerSleep" data-key="settings-power">${t('settingsLink.powerSleep')}</button></p>
      ${card.screenOff === 'offer' ? html`<div class="report-row">
        <p class="hint">${t('battery.offer')}</p>
        ${s.fixes.some((f) => f.id === 'screen-off-battery')
          // Straight to the fix, like the other See fix links.
          ? html`<button class="btn btn-small" data-action="seeFix" data-arg="screen-off-battery" data-key="battery-to-fixes"
              aria-label="${t('home.seeFixLabel', { area: t('name.fix.screenOffBattery') })}">${t('home.seeFix')}</button>`
          // No check yet, so no row to point at: open Fixes.
          : html`<button class="btn btn-small" data-action="go" data-arg="fixes" data-key="battery-to-fixes">${t('nav.fixes')}</button>`}
      </div>` : ''}
    </section>`;
}
