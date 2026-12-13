// Background apps: Chrome, Edge, Discord and Wallpaper Engine while you
// play, and what each costs right now. The rules are in core/src/bgapps.rs.
//
// TweakHawk changes only what it can back up, read back and put back:
// Chrome's and Edge's own policies, one key in Discord's settings file
// (only while Discord is closed), and Wallpaper Engine's own stop and play
// command at Game mode. The rest is a checklist with where to click,
// because those switches live inside each app.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { toggle } from '../components/controls.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, AppsState, BgAppsReport, BgCard, CostRow } from '../types.js';

/** One "Do this in the app" row: where to click, and what it costs you. */
interface Step {
  id: string;
  title: TextKey;
  where: TextKey;
}

export const DISCORD_STEPS: Step[] = [
  { id: 'discord-gamemode', title: 'apps.discord.gameMode', where: 'apps.discord.gameMode.where' },
  { id: 'discord-motion', title: 'apps.discord.motion', where: 'apps.discord.motion.where' },
  { id: 'discord-gifs', title: 'apps.discord.gifs', where: 'apps.discord.gifs.where' },
  { id: 'discord-overlay', title: 'apps.discord.overlay', where: 'apps.discord.overlay.where' },
  { id: 'discord-voice', title: 'apps.discord.voice', where: 'apps.discord.voice.where' },
  { id: 'discord-stream', title: 'apps.discord.stream', where: 'apps.discord.stream.where' },
];

export const STEAM_STEPS: Step[] = [
  { id: 'steam-lowperf', title: 'apps.steam.lowPerf', where: 'apps.steam.lowPerf.where' },
  { id: 'steam-lowband', title: 'apps.steam.lowBand', where: 'apps.steam.lowBand.where' },
  { id: 'steam-overlay', title: 'apps.steam.overlay', where: 'apps.steam.overlay.where' },
];

export const SPOTIFY_STEPS: Step[] = [
  { id: 'spotify-hwaccel', title: 'apps.spotify.hwAccel', where: 'apps.spotify.hwAccel.where' },
];

export const WALLPAPER_STEPS: Step[] = [
  { id: 'wallpaper-fullscreen', title: 'apps.wallpaper.fullscreen', where: 'apps.wallpaper.fullscreen.where' },
];

/** Every step id, so a saved tick can be checked against them. */
export const STEP_IDS = [...DISCORD_STEPS, ...STEAM_STEPS, ...SPOTIFY_STEPS, ...WALLPAPER_STEPS].map((x) => x.id);

/** The choices each card offers. "Off" for the graphics switches asks twice. */
const CHOICES: Record<string, { choice: string; label: TextKey }[]> = {
  'chrome-memsaver': [
    { choice: 'on', label: 'apps.choice.on' },
    { choice: 'max', label: 'apps.choice.max' },
  ],
  'chrome-hwaccel': [{ choice: 'off', label: 'apps.choice.off' }],
  'edge-sleeping-tabs': [{ choice: 'on', label: 'apps.choice.turnOn' }],
  'edge-hwaccel': [{ choice: 'off', label: 'apps.choice.off' }],
  'discord-hwaccel': [{ choice: 'off', label: 'apps.choice.off' }],
};

/** The cards whose change trades GPU work for CPU work, so they ask twice. */
export const ASKS_TWICE = ['chrome-hwaccel', 'edge-hwaccel', 'discord-hwaccel'];

/** States where a card can't change: the app isn't there, someone else's
 *  policy sets it, Windows wouldn't let TweakHawk read it, or Discord is open. */
const LOCKED: BgCard['state'][] = ['missing', 'managed', 'unknown', 'closed'];

const STATE_TEXT: Record<BgCard['state'], TextKey> = {
  default: 'apps.state.default',
  on: 'apps.state.on',
  max: 'apps.state.max',
  off: 'apps.state.off',
  managed: 'apps.state.managed',
  missing: 'apps.state.missing',
  unknown: 'apps.state.unknown',
  closed: 'apps.state.closed',
  mixed: 'apps.state.mixed',
};

/** The choice a card already shows, so its button reads as picked. */
function picked(c: BgCard): string {
  if (c.id === 'chrome-memsaver') return c.state === 'max' ? 'max' : c.state === 'on' ? 'on' : '';
  return c.state;
}

function findCard(r: BgAppsReport, id: string): BgCard | undefined {
  return r.cards.find((c) => c.id === id);
}

/** "2.1 GB" or "610 MB". */
export function ramText(bytes: number): string {
  const gb = bytes / 1024 ** 3;
  return gb >= 1 ? t('apps.cost.gb', { n: gb.toFixed(1) }) : t('apps.cost.mb', { n: Math.round(bytes / 1024 ** 2) });
}

/** "3.2% CPU · 6% graphics card", with a dash for a number Windows didn't give yet. */
export function useText(r: CostRow): string {
  const pct = (n: number | null) => (n === null ? '–' : `${n < 10 ? n.toFixed(1) : Math.round(n)}%`);
  return t('apps.cost.use', { ram: ramText(r.ram), cpu: pct(r.cpu), gpu: pct(r.gpu) });
}

function costMeter(a: AppsState): SafeHtml {
  const rows = [...a.cost].sort((x, y) => y.ram - x.ram);
  return html`
    <section class="group" aria-labelledby="apps-cost">
      <h2 class="group-title" id="apps-cost">${t('apps.cost.title')}</h2>
      <p class="group-note">${t('apps.cost.note')}</p>
      ${rows.length === 0
        ? html`<p class="row-meta">${t('apps.cost.none')}</p>`
        : html`<ul class="list" data-apps="cost">${rows.map((r) => html`
          <li class="row">
            <div class="row-text">
              <p class="row-title">${r.family}</p>
              <p class="row-sub">${useText(r)}</p>
            </div>
            <span class="row-meta">${r.count === 1 ? t('apps.cost.one') : t('apps.cost.many', { n: r.count })}</span>
          </li>`)}</ul>`}
    </section>`;
}

/** What Game mode does to these apps, from Settings, so it's clear what
 *  happens when a game starts. */
function gameTime(s: AppState): SafeHtml {
  const { gameModePowerPlan: plan, gameModeCalmApps: calm, gameModeStopWallpaper: wall } = s.settings;
  const bits: SafeHtml[] = [];
  if (calm) bits.push(html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>${t('apps.gameTime.calm')}</span>`);
  if (wall) bits.push(html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>${t('apps.gameTime.wallpaper')}</span>`);
  if (plan) bits.push(html`<span class="chip"><span class="dot" aria-hidden="true"></span>${t('apps.gameTime.plan')}</span>`);
  return html`
    <div class="strip apps-gametime">
      <span class="strip-label">${s.gameMode ? t('apps.gameTime.on') : t('apps.gameTime.off')}</span>
      ${bits.length > 0 ? bits : html`<span class="chip">${t('apps.gameTime.nothing')}</span>`}
      <button class="link" data-action="openSettingsArea" data-arg="gameMode" data-key="apps-gm-settings">${t('apps.gameTime.settings')}</button>
    </div>`;
}

/** One setting row on a card: what's set now, its buttons, its Undo. */
function settingRow(s: AppState, r: BgAppsReport, id: string, title: TextKey, why: TextKey): SafeHtml {
  const c = findCard(r, id);
  if (!c) return html``;
  const a = s.apps;
  const busy = a.busy !== null;
  const locked = LOCKED.includes(c.state);
  const needsAdmin = id.startsWith('chrome') || id.startsWith('edge');
  const noAdmin = needsAdmin && !r.admin && !locked;
  const now = picked(c);
  const buttons = (CHOICES[id] ?? []).map((x) => {
    const on = now === x.choice;
    const off = busy || locked || noAdmin || on;
    return html`<button class="btn btn-small ${on ? 'is-picked' : ''}" data-action="appsSet" data-arg="${id}:${x.choice}" data-key="apps-${id}-${x.choice}"
      ${on ? html`aria-pressed="true"` : ''} ${off ? html`aria-disabled="true"` : ''}>${a.busy === `${id}:${x.choice}` ? t('apps.working') : t(x.label)}</button>`;
  });
  const undo = c.ours
    ? html`<button class="btn btn-small" data-action="appsUndo" data-arg="${id}" data-key="apps-${id}-undo" ${busy ? html`aria-disabled="true"` : ''}>${icon('undo')}${a.busy === `${id}:undo` ? t('apps.working') : t('apps.undo')}</button>`
    : '';
  const confirm = a.confirm === id
    ? html`
      <div class="callout apps-confirm" role="group" aria-label="${t('apps.confirm.label')}">
        ${icon('warn')}
        <div>
          <p>${id === 'discord-hwaccel' ? t('apps.confirm.discord') : t('apps.confirm.browser')}</p>
          <div class="row-actions">
            <button class="btn btn-small btn-primary" data-action="appsConfirm" data-arg="${id}" data-key="apps-${id}-yes">${t('apps.confirm.yes')}</button>
            <button class="link" data-action="appsCancel" data-key="apps-${id}-cancel">${t('apps.confirm.cancel')}</button>
          </div>
        </div>
      </div>`
    : '';
  const note = a.note?.card === id
    ? html`<p class="${a.note.tone === 'bad' ? 'text-orange' : 'text-good'} apps-note" role="status">${a.note.text}</p>`
    : '';
  return html`
    <li class="row row-top" data-apps-card="${id}">
      <div class="row-text">
        <p class="row-title">${t(title)} <span class="tag ${c.ours ? 'tag-on' : 'tag-pick'}">${t(STATE_TEXT[c.state])}</span></p>
        <p class="row-sub">${t(why)}</p>
        <p class="row-meta">${c.detail}</p>
        ${noAdmin ? html`<p class="row-meta text-orange">${t('apps.needsAdmin')}</p>` : ''}
        ${confirm}
        ${note}
      </div>
      <div class="row-actions">${buttons}${undo}</div>
    </li>`;
}

function stepRows(a: AppsState, steps: Step[]): SafeHtml {
  return html`<ul class="list apps-steps">${steps.map((x) => {
    const done = a.done.includes(x.id);
    return html`
      <li class="row ${done ? 'is-done' : ''}">
        <div class="row-text">
          <p class="row-title">${t(x.title)}</p>
          <p class="row-sub">${t(x.where)}</p>
        </div>
        <button class="btn btn-small" data-action="appsStepDone" data-arg="${x.id}" data-key="apps-step-${x.id}" aria-pressed="${String(done)}">
          ${done ? html`${icon('check')}${t('apps.step.done')}` : t('apps.step.markDone')}
        </button>
      </li>`;
  })}</ul>`;
}

function appCard(id: string, name: string, lead: TextKey, body: SafeHtml): SafeHtml {
  return html`
    <section class="group apps-app" aria-labelledby="apps-${id}" data-key="apps-${id}">
      <h2 class="group-title" id="apps-${id}">${name}</h2>
      <p class="group-note">${t(lead)}</p>
      ${body}
    </section>`;
}

function chromeCard(s: AppState, r: BgAppsReport): SafeHtml {
  return appCard('chrome', 'Chrome', 'apps.chrome.lead', html`
    <ul class="list">${settingRow(s, r, 'chrome-memsaver', 'apps.chrome.memSaver', 'apps.chrome.memSaver.why')}</ul>
    <h3 class="group-title apps-advanced">${t('apps.advanced')}</h3>
    <ul class="list">${settingRow(s, r, 'chrome-hwaccel', 'apps.hwAccel', 'apps.hwAccel.why')}</ul>
    <p class="row-meta">${t('apps.chrome.managed')}</p>
    <p class="row-meta">${t('apps.browserBackground')}</p>`);
}

function edgeCard(s: AppState, r: BgAppsReport): SafeHtml {
  return appCard('edge', 'Edge', 'apps.edge.lead', html`
    <ul class="list">${settingRow(s, r, 'edge-sleeping-tabs', 'apps.edge.sleeping', 'apps.edge.sleeping.why')}</ul>
    <h3 class="group-title apps-advanced">${t('apps.advanced')}</h3>
    <ul class="list">${settingRow(s, r, 'edge-hwaccel', 'apps.hwAccel', 'apps.hwAccel.why')}</ul>
    <p class="row-meta">${t('apps.edge.managed')}</p>`);
}

function discordCard(s: AppState, r: BgAppsReport): SafeHtml {
  const builds = r.discord.length > 1 ? html`<p class="row-meta">${t('apps.discord.builds', { list: r.discord.map((d) => d.name).join(', ') })}</p>` : '';
  return appCard('discord', 'Discord', 'apps.discord.lead', html`
    <ul class="list">${settingRow(s, r, 'discord-hwaccel', 'apps.discord.hwAccel', 'apps.discord.hwAccel.why')}</ul>
    ${builds}
    <h3 class="group-title">${t('apps.discord.inApp')}</h3>
    <p class="group-note">${t('apps.step.note')}</p>
    ${stepRows(s.apps, DISCORD_STEPS)}`);
}

function wallpaperCard(s: AppState, r: BgAppsReport): SafeHtml {
  const w = r.wallpaper;
  const status = w.stoppedByUs ? t('apps.wallpaper.stopped') : w.running ? t('apps.wallpaper.running') : t('apps.wallpaper.notRunning');
  const title = t('apps.wallpaper.switch');
  return appCard('wallpaper', 'Wallpaper Engine', 'apps.wallpaper.lead', html`
    <ul class="list">
      <li class="row">
        <div class="row-text">
          <p class="row-title">${title}</p>
          <p class="row-sub">${t('apps.wallpaper.switch.why')}</p>
          <p class="row-meta">${status}</p>
        </div>
        ${toggle({ on: s.settings.gameModeStopWallpaper, label: title, action: 'toggleSetting', arg: 'gameModeStopWallpaper', key: 'apps-wallpaper-switch' })}
      </li>
    </ul>
    ${stepRows(s.apps, WALLPAPER_STEPS)}`);
}

function steamCard(s: AppState): SafeHtml {
  return appCard('steam', 'Steam', 'apps.steam.lead', stepRows(s.apps, STEAM_STEPS));
}

function spotifyCard(s: AppState): SafeHtml {
  return appCard('spotify', 'Spotify', 'apps.spotify.lead', stepRows(s.apps, SPOTIFY_STEPS));
}

export function renderApps(s: AppState): SafeHtml {
  const a = s.apps;
  const running = a.phase === 'running';
  const head = html`
    <div class="page-head">
      <div class="head-text">
        <h1>${t('apps.title')}</h1>
        <p class="lead">${t('apps.lead')}</p>
        <p class="hint">${t('apps.hint')}</p>
      </div>
      <div class="head-actions">
        <button class="btn btn-primary" data-action="loadApps" data-key="apps-refresh" ${running || a.busy ? html`aria-disabled="true"` : ''}>
          ${icon('refresh')}${running ? t('apps.looking') : t('apps.refresh')}
        </button>
      </div>
    </div>`;
  const error = a.error ? html`<p class="callout">${icon('warn')}<span>${t('apps.error', { error: a.error })}</span></p>` : '';
  const r = a.report;
  if (!r) {
    const loading = running || (a.phase === 'idle' && !a.error);
    return html`${head}${error}${loading ? html`<ul class="list"><li class="row row-loading"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li></ul>` : ''}`;
  }
  const has = (id: string) => findCard(r, id)?.state !== 'missing';
  const chrome = has('chrome-memsaver');
  const edge = has('edge-sleeping-tabs');
  const discord = r.discord.length > 0;
  const missing = [!chrome ? 'Chrome' : '', !edge ? 'Edge' : '', !discord ? 'Discord' : ''].filter(Boolean);
  return html`
    ${head}
    ${error}
    ${gameTime(s)}
    ${costMeter(a)}
    ${chrome ? chromeCard(s, r) : ''}
    ${discord ? discordCard(s, r) : ''}
    ${wallpaperCard(s, r)}
    ${edge ? edgeCard(s, r) : ''}
    ${steamCard(s)}
    ${spotifyCard(s)}
    ${missing.length > 0 ? html`<p class="row-meta">${t('apps.notInstalled', { list: missing.join(', ') })}</p>` : ''}
    <section class="group" aria-labelledby="apps-never">
      <h2 class="group-title" id="apps-never">${t('apps.never.title')}</h2>
      <p class="group-note">${t('apps.never')}</p>
    </section>`;
}
