// USB ports: where your mouse and keyboard are plugged in, and whether a
// better port is free. Only reads. The rules are in core/src/usb.rs.
//
// Windows knows which controller and port number a device is on, not which
// hole on the case that is. So the screen shows where each device is now:
// move it, press Refresh, and its badge updates.
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, UsbController, UsbDevice, UsbReport, UsbVerdict } from '../types.js';

const badges: Record<UsbVerdict, { text: string; tone: string }> = {
  best: { text: 'Right port', tone: 'best' },
  good: { text: 'Good', tone: 'good' },
  move: { text: 'Move it', tone: 'move' },
  notusb: { text: 'No port needed', tone: 'none' },
};

const speedText = { low: 'USB 1.0 speed', full: 'USB 1.1 speed', high: 'USB 2.0 speed', super: 'USB 3 speed' } as const;

function kindText(d: UsbDevice): string {
  if (d.mouse && d.keyboard) return d.wireless ? 'Mouse and keyboard receiver' : 'Mouse with extra keys';
  if (d.mouse) return d.wireless ? 'Wireless mouse' : 'Mouse';
  return d.wireless ? 'Wireless keyboard' : 'Keyboard';
}

/** Where it is now, in a few words: "Controller 1 · port 3 · no hub". */
function whereText(d: UsbDevice, controllers: UsbController[]): string {
  if (d.verdict === 'notusb') return d.reasons[0] ?? '';
  const c = controllers.find((x) => x.label === d.controller);
  const bits = [c ? `${c.label} (${c.maker})` : 'Unknown controller'];
  if (d.port !== null) bits.push(`port ${d.port}`);
  bits.push(d.hubs.length === 0 ? 'no hub' : `through ${d.hubs.join(', ')}`);
  return bits.join(' · ');
}

/** The same device in the report before, if it was there. Most mice and
 *  keyboards have no serial number, so Windows gives them a new id in a new
 *  port: then the model ids decide, as long as only one of that model is plugged in. */
function sameDevice(d: UsbDevice, before: UsbReport, now: UsbReport | null): UsbDevice | undefined {
  const byId = before.devices.find((x) => x.id === d.id);
  if (byId) return byId;
  const was = before.devices.filter((x) => x.model === d.model);
  const is = now?.devices.filter((x) => x.model === d.model) ?? [d];
  return was.length === 1 && is.length === 1 ? was[0] : undefined;
}

/** What changed since the last Refresh, if this device was there before. */
function changeText(d: UsbDevice, before: UsbReport | null, now: UsbReport | null = null): string {
  if (!before) return '';
  const old = sameDevice(d, before, now);
  if (!old) return '';
  // Hubs can share a name, so the place (by ids) decides, not the names.
  const moved = old.place !== d.place;
  if (!moved) return '';
  if (old.verdict !== d.verdict) return `Moved. It was "${badges[old.verdict].text}", now "${badges[d.verdict].text}".`;
  return 'Moved to another port. Same result as before.';
}

function deviceCard(d: UsbDevice, r: UsbReport, before: UsbReport | null): SafeHtml {
  const b = badges[d.verdict];
  const change = changeText(d, before, r);
  const facts: string[] = [];
  if (d.pollHz !== null) facts.push(`${d.pollHz} Hz`);
  if (d.speed !== null) facts.push(speedText[d.speed]);
  return html`
    <article class="card port-card port-${b.tone}" data-key="usb-${d.id}">
      <div class="card-top">
        <div class="port-name">
          <span class="port-icon">${icon(d.mouse ? 'mouse' : 'keyboard')}</span>
          <div class="row-text">
            <p class="row-title">${d.name}</p>
            <p class="row-sub">${kindText(d)}</p>
          </div>
        </div>
        <span class="port-badge"><span class="dot" aria-hidden="true"></span>${b.text}</span>
      </div>
      <p class="port-where">${whereText(d, r.controllers)}</p>
      ${facts.length > 0 ? html`<p class="row-meta">${facts.join(' · ')}</p>` : ''}
      ${change ? html`<p class="port-change">${icon('refresh')}${change}</p>` : ''}
      ${d.verdict === 'notusb' ? '' : html`<ul class="port-reasons">${d.reasons.map((x) => html`<li>${x}</li>`)}</ul>`}
      ${d.tip ? html`<p class="callout port-tip">${icon('info')}<span>${d.tip}</span></p>` : ''}
      ${d.fastPollNote ? html`<p class="callout port-tip">${icon('info')}<span>${d.fastPollNote}</span></p>` : ''}
    </article>`;
}

/** What changed at the last Refresh, as plain sentences for screen readers.
 *  (The page is redrawn each time, so main.ts announces these itself.) */
export function usbChanges(s: AppState): string[] {
  const r = s.usb.report;
  if (!r) return [];
  return r.devices.flatMap((d) => {
    const change = changeText(d, s.usb.before, r);
    return change ? [`${d.name}: ${change}`] : [];
  });
}

function controllerRow(c: UsbController): SafeHtml {
  const sub = c.devices.length === 0 ? 'Nothing plugged in' : c.devices.join(', ');
  return html`
    <li class="row row-top">
      <div class="row-text">
        <p class="row-title">${c.label}: ${c.maker}</p>
        <p class="row-sub">${c.name}</p>
        <p class="row-meta">${sub}</p>
        ${c.busy.length > 0 ? html`<p class="row-meta text-orange">Busy: ${c.busy.join(', ')}</p>` : ''}
      </div>
    </li>`;
}

function when(iso: string): string {
  if (!iso) return '';
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
}

export function renderPorts(s: AppState): SafeHtml {
  const u = s.usb;
  const running = u.phase === 'running';
  const r = u.report;
  const checked = when(u.checkedAt);
  const head = html`
    <div class="page-head">
      <div class="head-text">
        <h1>USB ports</h1>
        <p class="lead">Where your mouse and keyboard are plugged in, and whether a better port is free.</p>
        <p class="hint">Moved something? Press Refresh and the badges update.${checked ? ` Last looked at ${checked}.` : ''}</p>
      </div>
      <div class="head-actions">
        <button class="btn btn-primary" data-action="checkPorts" data-key="ports-refresh" ${running ? html`aria-disabled="true"` : ''}>
          ${icon('refresh')}${running ? 'Looking…' : 'Refresh'}
        </button>
      </div>
    </div>`;

  const error = u.error ? html`<p class="callout">${icon('warn')}<span>Couldn't look at the USB ports: ${u.error}${r || running ? '' : ' Press Refresh to try again.'}</span></p>` : '';
  if (!r) {
    // A first look that failed leaves the phase idle with an error: show the
    // error and the Refresh button, not a loading row that never finishes.
    const loading = running || (u.phase === 'idle' && !u.error);
    return html`${head}${error}${loading ? html`<ul class="list"><li class="row row-loading"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li></ul>` : ''}`;
  }

  const usbDevices = r.devices.filter((d) => d.verdict !== 'notusb');
  const toMove = usbDevices.filter((d) => d.verdict === 'move').length;
  const summary = usbDevices.length === 0
    ? html`<span class="chip">No USB mouse or keyboard found</span>`
    : toMove > 0
      ? html`<span class="chip chip-warn"><span class="dot" aria-hidden="true"></span>${toMove} to move</span>`
      : html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>All in good ports</span>`;

  return html`
    ${head}
    ${error}
    <div class="strip">${summary}<span class="meter">${r.controllers.length} USB ${r.controllers.length === 1 ? 'controller' : 'controllers'}</span></div>
    ${r.devices.length > 0 ? html`<div class="port-cards">${r.devices.map((d) => deviceCard(d, r, u.before))}</div>` : ''}
    ${r.controllers.length > 0 ? html`
      <section class="group" aria-labelledby="usb-controllers">
        <h2 class="group-title" id="usb-controllers">Controllers</h2>
        <p class="group-note">Each controller runs a set of ports. The ones by Intel or AMD are part of the motherboard.</p>
        <ul class="list">${r.controllers.map(controllerRow)}</ul>
      </section>` : ''}
    <section class="group" aria-labelledby="usb-limits">
      <h2 class="group-title" id="usb-limits">What Windows can't tell</h2>
      <ul class="list">
        <li class="row row-top"><div class="row-text">
          <p class="row-title">Which hole on the case is which</p>
          <p class="row-sub">Windows knows the controller and port number, not where the port is. Ports on the back of a desktop come straight off the motherboard. Front ports and monitor ports often go through a hub.</p>
        </div></li>
        <li class="row row-top"><div class="row-text">
          <p class="row-title">The real delay from a click to the screen</p>
          <p class="row-sub">That needs a camera or a special tester to measure, so FrameForge doesn't guess it. Ports on the same controller with no hub are as quick as each other.</p>
        </div></li>
      </ul>
    </section>`;
}
