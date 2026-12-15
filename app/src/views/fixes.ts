// Fixes: plain groups instead of a filter. Every row carries its tier tag
// (Safe, Optional or Advanced, see tierOf).
//   Safe           = safe, and you can undo them. Picked for you.
//   Optional       = read first. You decide.
//   Clean up       = frees space by deleting files, with each one's size.
//                    Never fps, never undoable, never picked for you.
//   Advanced       = helps some PCs and hurts others. Never picked for you,
//                    and closed until you open it, with a warning and a
//                    restore point reminder.
//   Do it yourself = the app explains, you make the change (BIOS, drivers).
//                    Each step offers Show me how and Skip, and the few safe
//                    ones Do it for me too (see doItForMe.ts).
// Risky changes are never applied by the app.
//
// Search and the filter pills only change which rows show, never what's
// picked, and the plan card always lists every picked fix. Below the groups,
// "Already set or doesn't apply" lists the fixes this check didn't offer.
import { t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { isOneDrive, shownFixes, shownScore, sizeWords } from '../format.js';
import { toggle } from '../components/controls.js';
import { icon } from '../icons.js';
import { oneDriveTip } from '../components/oneDriveTip.js';
import { previewButton, previewList } from '../components/preview.js';
import { CLEANUP_FIXES, deletesFiles, FIX_FILTERS, fixShows, kindText, notOffered, notOfferedShows, resultChip, SHADER_RESET, subMatches, chipDate, tierOf } from '../fixResults.js';
import type { NotOffered } from '../fixResults.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Fix, FixFilter, Tier } from '../types.js';
import { canDoItForMe, doItNote, PAGE_LABELS, skippedSteps, STEP_PAGES } from '../doItForMe.js';

export { CLEANUP_FIXES, SHADER_RESET };
const isCleanup = (f: Fix): boolean => CLEANUP_FIXES.includes(f.id);

function meta(s: AppState, f: Fix): SafeHtml {
  const bits: string[] = [];
  // Points only where a check took them off; disk cleanups free space; the
  // rest don't move the score, and we don't promise they will. Like the plan
  // card, never promise more than the room left to 100.
  const gain = Math.min(f.gain, Math.max(0, 100 - shownScore(s)));
  bits.push(gain === 1 ? t('fixes.gainOne') : gain > 0 ? t('fixes.gain', { n: gain }) : isCleanup(f) ? t('fixes.freesSpace') : t('fixes.noPoints'));
  // Do it yourself: the app changes nothing, so Undo and admin don't apply.
  if (f.infoOnly) bits.push(t('fixes.manualStep'), t('fixes.doneOutside'));
  else {
    bits.push(f.undoable ? t('fixes.canUndo') : t('fixes.cantUndo'));
    if (f.needsAdmin) bits.push(t('fixes.needsAdmin'));
  }
  return html`<p class="row-meta">${bits.join(' · ')}${f.risk === 'risky' ? html` · <span class="text-orange">${t('fixes.risky')}</span>` : ''}${f.restart
    ? html` · <span class="tag tag-restart">${restartBadge(f.restart)}</span>`
    : ''}${chip(s, f)}</p>`;
}

/** The short badge for what a fix needs before it shows. The fix's restart
 *  text comes from the Rust side in English, so these patterns match that
 *  text; the badge itself comes from en.ts. */
export function restartBadge(restart: string): string {
  if (/restart your pc/i.test(restart)) return t('fixes.badge.reboot');
  if (/sign out/i.test(restart)) return t('fixes.badge.signOut');
  if (/restart the game/i.test(restart)) return t('fixes.badge.restartGame');
  if (/windows starts/i.test(restart)) return t('fixes.badge.nextStart');
  if (/shut down/i.test(restart)) return t('fixes.badge.nextShutDown');
  if (/close the browser/i.test(restart)) return t('fixes.badge.closeBrowser');
  return restart;
}

/** The startup apps under "Turn off startup apps", each with its own switch. */
function appList(s: AppState, f: Fix): SafeHtml {
  if (!f.apps || f.apps.length === 0 || !f.selected) return html``;
  return html`
    <ul class="sublist" aria-label="${t('fixes.apps.list')}">
      ${f.apps.map((a) => {
        const locked = s.real && a.needsAdmin && !s.isAdmin;
        const note = locked ? t('fixes.apps.locked') : a.usuallySafe ? t('fixes.apps.safe') : t('fixes.apps.unsure');
        return html`
          <li>
            <div class="row-text">
              <p class="row-title">${a.name}</p>
              <p class="row-sub">${note}${a.noisy ? html` · <span class="tag tag-restart">${t('fixes.apps.noisy')}</span>` : ''}</p>
              ${a.command ? html`<p class="row-meta mono">${a.command}</p>` : ''}
              ${isOneDrive(a.name) ? oneDriveTip(`fixes-${a.id}`) : ''}
            </div>
            ${toggle({ on: a.selected && !locked, label: t(a.needsAdmin ? 'fixes.apps.toggleAll' : 'fixes.apps.toggle', { name: a.name }), action: 'toggleStartupApp', arg: a.id, key: `app-${a.id}`, disabled: locked })}
          </li>`;
      })}
    </ul>`;
}

/** Under "Empty the Recycle Bin", once it's on: the second box, which names
 *  the size. Without it ticked for this size, Apply leaves the bin alone. */
function recycleConfirm(s: AppState, f: Fix): SafeHtml {
  if (f.id !== 'recycle-bin' || !f.selected || !f.bytes) return html``;
  const ok = s.recycleOk === f.bytes;
  const label = t('fixes.recycle.confirm', { size: sizeWords(f.bytes) });
  return html`
    <ul class="sublist" aria-label="${t('fixes.recycle.list')}">
      <li>
        <div class="row-text">
          <p class="row-title">${label}</p>
          <p class="row-sub">${ok ? t('fixes.recycle.ready') : t('fixes.recycle.waiting')}</p>
        </div>
        ${toggle({ on: ok, label, action: 'toggleRecycleOk', key: 'recycle-ok' })}
      </li>
    </ul>`;
}

/** Under "Reset GPU shader caches", once it's on: the second box. Without
 *  it ticked for this size, Apply leaves the caches alone. */
function shaderConfirm(s: AppState, f: Fix): SafeHtml {
  if (f.id !== SHADER_RESET || !f.selected || !f.bytes) return html``;
  const ok = s.shaderOk === f.bytes;
  const label = t('fixes.shader.confirm', { size: sizeWords(f.bytes) });
  return html`
    <ul class="sublist" aria-label="${t('fixes.shader.list')}">
      <li>
        <div class="row-text">
          <p class="row-title">${label}</p>
          <p class="row-sub">${ok ? t('fixes.shader.ready') : t('fixes.shader.waiting')}</p>
        </div>
        ${toggle({ on: ok, label, action: 'toggleShaderOk', key: 'shader-ok' })}
      </li>
    </ul>`;
}

/** The scheduled tasks under "Choose scheduled tasks to turn off", each with
 *  its own switch. None is on until the person turns it on. */
function taskList(s: AppState, f: Fix): SafeHtml {
  if (!f.tasks || f.tasks.length === 0 || !f.selected) return html``;
  // Every task here needs admin, so they stay off in the real app without it.
  const locked = s.real && !s.isAdmin;
  return html`
    <ul class="sublist" aria-label="${t('fixes.tasks.list')}">
      ${f.tasks.map((task) => {
        const note = locked ? t('fixes.tasks.locked') : task.updater ? t('fixes.tasks.updater', { name: task.updater }) : t('fixes.tasks.unsure');
        return html`
          <li>
            <div class="row-text">
              <p class="row-title">${task.name}</p>
              <p class="row-sub">${note} · ${task.when}</p>
              <p class="row-meta mono">${task.folder}${task.program ? html` · ${task.program}` : ''}</p>
            </div>
            ${toggle({ on: task.selected && !locked, label: t('fixes.tasks.toggle', { name: task.name }), action: 'toggleTask', arg: task.id, key: `task-${task.id}`, disabled: locked })}
          </li>`;
      })}
    </ul>`;
}

const TIER_KEYS: Record<Tier, 'fixes.tier.safe' | 'fixes.tier.optional' | 'fixes.tier.advanced'> = {
  safe: 'fixes.tier.safe', optional: 'fixes.tier.optional', advanced: 'fixes.tier.advanced',
};

/** The tier tag after a fix's title. */
function tierTag(f: Fix): SafeHtml {
  const tier = tierOf(f);
  return html` <span class="tag tag-tier tag-tier-${tier}">${t(TIER_KEYS[tier])}</span>`;
}

/** The chip from a fix's last Apply, in its metadata line. */
function chip(s: AppState, f: Fix): SafeHtml {
  const checked = Date.parse(s.lastScan.date);
  // The shader reset deletes files too, so it gets the cleanup words.
  const c = resultChip(f, s.fixResults[f.id], deletesFiles(f.id), s.scan.phase === 'done' && Number.isFinite(checked) ? checked : 0);
  return c ? html` · <span class="tag tag-result tag-${c.tone}">${c.text}</span>` : html``;
}

function fixRow(s: AppState, f: Fix): SafeHtml {
  // Found by the search in a startup app's or task's name: say which.
  const inside = subMatches(f, s.fixQuery);
  return html`
    <li class="row row-top" data-fixrow="${f.id}">
      <div class="row-text">
        <p class="row-title">${f.title}${tierTag(f)}${f.bytes ? html` <span class="tag tag-size">${sizeWords(f.bytes)}</span>` : ''}</p>
        <p class="row-sub">${f.why}</p>
        ${inside.length ? html`<p class="row-meta">${t('fixes.search.inside', { list: inside.join(', ') })}</p>` : ''}
        ${f.infoOnly ? '' : f.howTo ? html`<p class="row-how"><strong>${t('fixes.how')}</strong> ${f.howTo}</p>` : ''}
        ${meta(s, f)}
        ${f.infoOnly ? choices(s, f) : ''}
        ${f.trial ? html`<p class="row-how">${trialNote(f)}</p>` : ''}
        ${appList(s, f)}
        ${taskList(s, f)}
        ${recycleConfirm(s, f)}
        ${shaderConfirm(s, f)}
        ${preview(s, f)}
      </div>
      ${f.infoOnly ? '' : toggle({ on: f.selected, label: f.title, action: 'toggleFix', arg: f.id, key: `fix-${f.id}` })}
    </li>`;
}

/** The three choices on a manual step: Do it for me (only the safe steps
 *  in doItForMe.ts), Show me how (the steps, and a Settings button where
 *  Windows has a page for it) and Skip. */
function choices(s: AppState, f: Fix): SafeHtml {
  const can = canDoItForMe(s, f);
  const howId = `fix-how-${f.id}`;
  const open = s.openPreview.includes(howId);
  const page = STEP_PAGES[f.id];
  const busy = isBusy(s);
  return html`
    <div class="assist" role="group" aria-label="${t('assist.label', { title: f.title })}">
      <p class="assist-lead">${can ? t('assist.leadCan') : t('assist.leadYours')}</p>
      ${can ? html`<p class="assist-does" id="does-${f.id}">${doItNote(f.id)}</p>` : ''}
      <div class="assist-choices">
        ${can ? html`<button class="btn btn-small btn-primary" data-action="doItForMe" data-arg="${f.id}" data-key="doit-${f.id}"
          aria-describedby="does-${f.id}" ${busy ? html`aria-disabled="true"` : ''}>${t('assist.doIt')}</button>` : ''}
        ${f.howTo ? html`<button class="btn btn-small" data-action="togglePreview" data-arg="${howId}" data-key="how-${f.id}"
          aria-expanded="${String(open)}" aria-controls="how-${f.id}-steps">${open ? t('assist.hideHow') : t('assist.showHow')}</button>` : ''}
        <button class="btn btn-small btn-quiet" data-action="skipStep" data-arg="${f.id}" data-key="skip-${f.id}">${t('assist.skip')}</button>
      </div>
      ${open && f.howTo ? html`
        <div class="assist-how" id="how-${f.id}-steps">
          <p class="row-how"><strong>${t('fixes.how')}</strong> ${f.howTo}</p>
          ${page ? html`<button class="btn btn-small" data-action="openSettings" data-arg="${page}" data-key="settings-${f.id}">${t(PAGE_LABELS[page])}</button>` : ''}
        </div>` : ''}
    </div>`;
}

/** Manual steps you skipped: one line each, with Bring back. */
function skippedGroup(s: AppState, fixes: Fix[]): SafeHtml {
  const rows = skippedSteps(s, fixes).filter((f) => fixShows(f, s.fixQuery, s.fixFilter));
  if (rows.length === 0) return html``;
  return html`
    <section class="group" aria-labelledby="g-skipped">
      <h2 class="group-title" id="g-skipped">${t('assist.skippedTitle')}</h2>
      <p class="group-note">${t('assist.skippedNote')}</p>
      <ul class="list">${rows.map((f) => html`
        <li class="row">
          <div class="row-text"><p class="row-title">${f.title}</p></div>
          <button class="btn btn-small" data-action="unskipStep" data-arg="${f.id}" data-key="unskip-${f.id}">${t('assist.bringBack')}</button>
        </li>`)}</ul>
    </section>`;
}

/** Why a trial is under Advanced, and what to do about it. */
function trialNote(f: Fix): string {
  const caveat = f.id === 'hags' ? t('fixes.trial.hags') : t('fixes.trial.depends');
  return `${caveat} ${t('fixes.trial.test')}`;
}

/** "What will this change?" under a fix TweakHawk applies. */
function preview(s: AppState, f: Fix): SafeHtml {
  if (f.infoOnly || !f.changes?.length) return html``;
  const open = s.openPreview.includes(`fix-${f.id}`);
  return html`${previewButton(`fix-${f.id}`, open)}${open ? previewList(`fix-${f.id}`, f.changes, f.restart) : ''}`;
}

function group(s: AppState, id: string, title: string, note: string, all: Fix[]): SafeHtml {
  const fixes = all.filter((f) => fixShows(f, s.fixQuery, s.fixFilter));
  if (fixes.length === 0) return html``;
  return html`
    <section class="group" aria-labelledby="${id}">
      <h2 class="group-title" id="${id}">${title}</h2>
      <p class="group-note">${note}</p>
      <ul class="list stagger">${fixes.map((f) => fixRow(s, f))}</ul>
    </section>`;
}

/** Advanced: closed until opened, with the warning and the restore point
 *  reminder above its rows. A search or a filter opens it, so a match isn't
 *  hidden. While it's closed, it says how many of its fixes are picked. */
function advancedGroup(s: AppState, all: Fix[]): SafeHtml {
  const fixes = all.filter((f) => fixShows(f, s.fixQuery, s.fixFilter));
  if (fixes.length === 0) return html``;
  const narrowed = s.fixQuery.trim() !== '' || s.fixFilter !== 'all';
  const open = s.advancedOpen || narrowed;
  // Same rule as the plan card: a shader reset without its second box does nothing.
  const picked = fixesThatDoSomething(fixes, s.recycleOk, s.shaderOk).filter((f) => f.selected).length;
  return html`
    <section class="group group-advanced" aria-labelledby="g-try">
      <h2 class="group-title" id="g-try">${t('fixes.group.adv')}</h2>
      <p class="group-note">${t('fixes.group.advNote')}</p>
      ${narrowed ? '' : html`<button class="link preview-toggle" data-action="toggleAdvanced" data-key="adv-toggle"
        aria-expanded="${String(open)}" aria-controls="adv-list">${open
          ? t('fixes.adv.hide')
          : fixes.length === 1 ? t('fixes.adv.showOne') : t('fixes.adv.show', { n: fixes.length })}</button>`}
      ${!open && picked > 0 ? html`<p class="hint">${picked === 1 ? t('fixes.adv.pickedOne') : t('fixes.adv.picked', { n: picked })}</p>` : ''}
      ${open ? html`
        <div class="adv-warn" role="note">
          <p><strong>${t('fixes.adv.warnTitle')}</strong> ${t('fixes.adv.warn')}</p>
          <p>${s.settings.restorePoint ? t('fixes.adv.restoreOn') : t('fixes.adv.restoreOff')}</p>
        </div>
        <ul class="list stagger" id="adv-list">${fixes.map((f) => fixRow(s, f))}</ul>` : ''}
    </section>`;
}

/** Fixes TweakHawk can apply that would change something. Same rule as
 *  applyFixes: "Startup apps" with no app ticked, "Scheduled tasks" with no
 *  task ticked, or the Recycle Bin without the second box ticked for the
 *  size shown, does nothing, so it's left out. Home counts from this list
 *  too, so the two screens agree. */
export function fixesThatDoSomething(fixes: Fix[], recycleOk?: number, shaderOk?: number): Fix[] {
  const noStartupApps = !fixes.find((f) => f.id === 'startup')?.apps?.some((a) => a.selected);
  const noTasks = !fixes.find((f) => f.id === 'sched-tasks')?.tasks?.some((task) => task.selected);
  const bin = fixes.find((f) => f.id === 'recycle-bin');
  const noRecycleOk = !bin?.bytes || recycleOk !== bin.bytes;
  const shader = fixes.find((f) => f.id === SHADER_RESET);
  const noShaderOk = !shader?.bytes || shaderOk !== shader.bytes;
  return fixes.filter((f) => !f.infoOnly && !(f.id === 'startup' && noStartupApps) && !(f.id === 'sched-tasks' && noTasks) && !(f.id === 'recycle-bin' && noRecycleOk) && !(f.id === SHADER_RESET && noShaderOk));
}

/** The ring on the Clean up hero: how much of what's ready to review is ticked. */
function cleanupRing(picked: number, all: number): SafeHtml {
  const r = 26;
  const c = 2 * Math.PI * r;
  const part = all > 0 ? Math.max(0, Math.min(1, picked / all)) : 0;
  return html`
    <svg class="clean-ring" viewBox="0 0 64 64" width="64" height="64" aria-hidden="true" focusable="false">
      <circle class="ring-track" cx="32" cy="32" r="${r}" fill="none" stroke-width="7"/>
      <circle class="clean-ring-arc" cx="32" cy="32" r="${r}" fill="none" stroke-width="7" stroke-linecap="round"
        stroke-dasharray="${c.toFixed(1)} ${c.toFixed(1)}" stroke-dashoffset="${(c * (1 - part)).toFixed(1)}" transform="rotate(-90 32 32)"/>
    </svg>`;
}

/** Old installers in Downloads: none ticked, each one can be shown in File
 *  Explorer, and the ticked ones go to the Recycle Bin after one more OK. */
function oldInstallers(s: AppState): SafeHtml {
  const w = s.sweep;
  if (w.list.length === 0 && !w.note && !w.error) return html``;
  const ticked = w.list.filter((x) => w.picked.includes(x.name));
  const tickedBytes = ticked.reduce((a, x) => a + x.bytes, 0);
  return html`
    <div class="sweep" aria-labelledby="sweep-title">
      <p class="group-sub" id="sweep-title">${t('sweep.title')}</p>
      <p class="group-note">${t('sweep.note')}</p>
      ${w.error ? html`<p class="callout">${icon('warn')}<span>${t('sweep.error', { why: w.error })}</span></p>` : ''}
      ${w.list.length > 0 ? html`
        <ul class="list">
          ${w.list.map((x) => html`
            <li class="row">
              <div class="row-text">
                <p class="row-title">${x.name} <span class="tag tag-size">${sizeWords(x.bytes)}</span></p>
                <p class="row-sub">${t('sweep.age', { n: x.ageDays })}</p>
              </div>
              <button class="icon-btn" data-action="openInstaller" data-arg="${x.name}" data-key="sweep-open-${x.name}"
                title="${t('sweep.show')}" aria-label="${t('sweep.showNamed', { name: x.name })}">${icon('folder')}</button>
              ${toggle({ on: w.picked.includes(x.name), label: x.name, action: 'toggleInstaller', arg: x.name, key: `sweep-${x.name}`, disabled: w.busy })}
            </li>`)}
        </ul>` : ''}
      ${w.confirm ? html`
        <div class="strip sweep-confirm" role="group" aria-label="${t('sweep.confirmLabel')}">
          <span>${t('sweep.confirm', { n: ticked.length, size: sizeWords(tickedBytes) })}</span>
          <button class="btn btn-small btn-primary" data-action="recycleInstallers" data-key="sweep-go">${icon('recycle')}${t('sweep.go')}</button>
          <button class="btn btn-small" data-action="cancelRecycleInstallers" data-key="sweep-cancel">${t('sweep.cancel')}</button>
        </div>`
        : html`
        <div class="row-actions">
          <button class="btn btn-small" data-action="askRecycleInstallers" data-key="sweep-ask" ${ticked.length === 0 || w.busy ? html`aria-disabled="true"` : ''}>
            ${icon('recycle')}${w.busy ? t('sweep.busy') : ticked.length === 0 ? t('sweep.pickFirst') : t('sweep.ask', { n: ticked.length, size: sizeWords(tickedBytes) })}</button>
          <button class="link" data-action="openInstaller" data-arg="" data-key="sweep-open-folder">${t('sweep.openFolder')}</button>
        </div>`}
      ${w.note ? html`<p class="row-meta ${w.note.tone === 'bad' ? 'text-orange' : ''}" role="status">${w.note.text}</p>` : ''}
    </div>`;
}

/** The Clean up card: a hero with what's ready to review, then the
 *  checklist (each cleanup with its size, and old installers) when opened. */
function cleanupGroup(s: AppState, fixes: Fix[], picked: Fix[], narrowed: boolean): SafeHtml {
  const rows = CLEANUP_FIXES.map((id) => fixes.find((f) => f.id === id)).filter((f): f is Fix => !!f && !f.infoOnly && fixShows(f, s.fixQuery, s.fixFilter));
  const installers = narrowed ? [] : s.sweep.list;
  if (rows.length === 0 && installers.length === 0 && !s.sweep.note) return html``;
  const free = picked.filter(isCleanup).reduce((sum, f) => sum + (f.bytes ?? 0), 0);
  const swept = installers.filter((x) => s.sweep.picked.includes(x.name)).reduce((a, x) => a + x.bytes, 0);
  // Everything on the card, ticked or not, so the total shows before a pick.
  const all = rows.reduce((sum, f) => sum + (f.bytes ?? 0), 0) + installers.reduce((a, x) => a + x.bytes, 0);
  // A search opens it, so a match inside isn't hidden.
  const open = s.cleanupOpen || narrowed;
  return html`
    <section class="group" aria-labelledby="g-clean">
      <h2 class="group-title" id="g-clean">${t('fixes.group.clean')}</h2>
      <p class="group-note">${t('fixes.group.cleanNote')}</p>
      <div class="card clean-hero">
        ${cleanupRing(free + swept, all)}
        <div class="clean-hero-text">
          <p class="card-value">${all > 0 ? t('fixes.clean.ready', { size: sizeWords(all) }) : t('fixes.clean.readyNone')}</p>
          <p class="card-sub"><strong>${free > 0 ? t('fixes.clean.free', { size: sizeWords(free) }) : t('fixes.clean.none')}</strong>${all > free ? html` · ${t('fixes.clean.upTo', { size: sizeWords(all) })}` : ''}</p>
        </div>
        ${narrowed ? '' : html`<button class="btn btn-small" data-action="toggleCleanup" data-key="clean-toggle" aria-expanded="${String(open)}" aria-controls="clean-list">
          ${open ? t('fixes.clean.hide') : t('fixes.clean.show')}</button>`}
      </div>
      ${open ? html`
        <div id="clean-list">
          ${rows.length > 0 ? html`<ul class="list stagger">${rows.map((f) => fixRow(s, f))}</ul>` : ''}
          ${narrowed ? '' : oldInstallers(s)}
        </div>` : ''}
    </section>`;
}

const FILTER_KEYS: Record<FixFilter, 'fixes.filter.all' | 'fixes.filter.picked' | 'fixes.filter.safe' | 'fixes.filter.restart'> = {
  all: 'fixes.filter.all', picked: 'fixes.filter.picked', safe: 'fixes.filter.safe', restart: 'fixes.filter.restart',
};

/** The search box, the filter pills and how many rows show. */
function tools(s: AppState, shown: number, total: number): SafeHtml {
  const narrowed = s.fixQuery.trim() !== '' || s.fixFilter !== 'all';
  return html`
    <div class="fix-tools">
      <input class="field fix-search" type="search" placeholder="${t('fixes.search.placeholder')}" aria-label="${t('fixes.search.label')}"
        value="${s.fixQuery}" data-model="fixQuery" data-key="fix-search" maxlength="60" spellcheck="false" autocomplete="off">
      <div class="pills" role="group" aria-label="${t('fixes.filter.label')}">
        ${FIX_FILTERS.map((id) => html`
          <button class="pill ${s.fixFilter === id ? 'is-active' : ''}" aria-pressed="${String(s.fixFilter === id)}"
            data-action="setFixFilter" data-arg="${id}" data-key="fix-filter-${id}">${t(FILTER_KEYS[id])}</button>`)}
      </div>
      <p class="hint" role="status" aria-live="polite">${narrowed ? t('fixes.search.count', { shown, total }) : ''}</p>
    </div>`;
}

/** "Already set or doesn't apply": the fixes this check didn't offer, each
 *  with its row's result and its own words. Closed until opened. */
function notOfferedGroup(s: AppState, rows: NotOffered[], narrowed: boolean): SafeHtml {
  if (rows.length === 0) return html``;
  // A search opens it, so a match inside isn't hidden.
  const open = s.notOfferedOpen || narrowed;
  return html`
    <section class="group" aria-labelledby="g-not">
      <h2 class="group-title" id="g-not">${t('fixes.not.title', { n: rows.length })}</h2>
      <p class="group-note">${t('fixes.not.note')}</p>
      ${narrowed ? '' : html`<button class="link preview-toggle" data-action="toggleNotOffered" data-key="not-toggle"
        aria-expanded="${String(open)}" aria-controls="not-list">${open ? t('fixes.not.hide') : t('fixes.not.show')}</button>`}
      ${open ? html`
        <ul class="list stagger" id="not-list">
          ${rows.map((n) => {
            const last = s.fixResults[n.id];
            return html`
              <li class="row row-top">
                <div class="row-text">
                  <p class="row-title">${n.area} <span class="tag tag-result tag-${n.kind === 'set' ? 'good' : 'neutral'}">${kindText(n.kind)}</span>${last?.result === 'applied'
                    ? html` <span class="tag tag-result tag-neutral">${t('fixes.chip.appliedBy', { date: chipDate(last.at) })}</span>`
                    : ''}</p>
                  <p class="row-sub">${n.reason || t('fixes.not.noRow')}</p>
                </div>
              </li>`;
          })}
        </ul>` : ''}
    </section>`;
}

export function renderFixes(s: AppState): SafeHtml {
  const fixes = shownFixes(s);
  const picked = fixesThatDoSomething(fixes, s.recycleOk, s.shaderOk).filter((f) => f.selected);
  // Capped the same way as Home, from the score the ring shows.
  const gain = Math.min(Math.max(0, 100 - shownScore(s)), picked.reduce((sum, f) => sum + f.gain, 0));
  const applying = s.busy === 'apply';
  const blocked = isBusy(s);

  if (s.real && fixes.length === 0) {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>${t('fixes.title')}</h1>
          <p class="lead">${s.scan.phase === 'running' ? t('fixes.leadEmptyChecking') : s.scan.phase === 'done' ? t('fixes.leadEmptyDone') : t('fixes.leadEmpty')}</p>
        </div>
        ${s.scan.phase === 'running' ? '' : html`<div class="head-actions"><button class="btn btn-primary" data-action="startScan" data-key="fixes-scan">${t('fixes.scan')}</button></div>`}
      </header>`;
  }

  // Search and pills: which rows show. What's picked stays as it is.
  const narrowed = s.fixQuery.trim() !== '' || s.fixFilter !== 'all';
  const shown = fixes.filter((f) => fixShows(f, s.fixQuery, s.fixFilter));
  const notHere = notOffered(s).filter((n) => notOfferedShows(n, s.fixQuery, s.fixFilter));
  const hiddenPicked = picked.filter((f) => !fixShows(f, s.fixQuery, s.fixFilter)).length;

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${t('fixes.title')}</h1>
        <p class="lead">${t('fixes.lead')}</p>
      </div>
    </header>

    <div class="split">
      <div class="split-main">
        ${tools(s, shown.length, fixes.length)}
        ${narrowed && shown.length === 0 && notHere.length === 0
          ? html`<div class="empty-note"><p>${t('fixes.search.none')}</p>
              <button class="btn btn-small" data-action="clearFixSearch" data-key="fix-clear">${t('fixes.search.clear')}</button></div>`
          : ''}
        ${group(s, 'g-rec', t('fixes.group.rec'), t('fixes.group.recNote'), fixes.filter((f) => tierOf(f) === 'safe' && !f.infoOnly && !isCleanup(f)))}
        ${group(s, 'g-opt', t('fixes.group.opt'), t('fixes.group.optNote'), fixes.filter((f) => tierOf(f) === 'optional' && !f.infoOnly && !isCleanup(f)))}
        ${cleanupGroup(s, fixes, picked, narrowed)}
        ${advancedGroup(s, fixes.filter((f) => tierOf(f) === 'advanced' && !f.infoOnly && !isCleanup(f)))}
        ${group(s, 'g-diy', t('fixes.group.diy'), t('fixes.group.diyNote'), fixes.filter((f) => f.infoOnly && !s.settings.skippedSteps.includes(f.id)))}
        ${skippedGroup(s, fixes)}
        ${notOfferedGroup(s, notHere, narrowed)}
      </div>

      <aside class="split-side" aria-labelledby="plan-title">
        <div class="side-card">
          <p class="card-title" id="plan-title">${t('fixes.plan')}</p>
          ${picked.length === 0
            ? html`<p class="card-value">${t('fixes.plan.none')}</p><p class="card-sub">${t('fixes.plan.noneSub')}</p>`
            : html`
              <div class="plan-score">
                <div class="plan-score-text">
                  <span class="plan-score-label">${t('fixes.plan.projected')}</span>
                  <span class="plan-score-nums">
                    <span class="plan-score-now">${shownScore(s)}</span>
                    <span class="card-arrow" aria-hidden="true">→</span>
                    <span class="plan-score-next">${Math.min(100, shownScore(s) + gain)}</span>
                  </span>
                </div>
                ${gain > 0 ? html`<span class="tag tag-good">+${gain}</span>` : ''}
              </div>
              <p class="card-value">${picked.length === 1 ? t('fixes.plan.one') : t('fixes.plan.many', { n: picked.length })}</p>
              <p class="card-sub">${gain === 1 ? t('fixes.gainOne') : t('fixes.gain', { n: gain })}</p>
              <ul class="plan-list">${picked.map((f) => html`<li><span>${f.title}${f.restart ? html` <span class="tag tag-restart">${restartBadge(f.restart)}</span>` : ''}</span></li>`)}</ul>
              <p class="plan-safety">${icon('shield')}<span>${t('fixes.plan.safetyNote')}</span></p>
              ${s.real
                ? html`<button class="btn btn-primary btn-block" data-action="askApply" data-arg="fixes" aria-describedby="apply-note" data-key="apply"
                    ${blocked ? html`aria-disabled="true"` : ''}>${applying ? t('fixes.applying') : picked.length === 1 ? t('fixes.applyOne') : t('fixes.applyMany')}</button>`
                : html`<button class="btn btn-primary btn-block" aria-disabled="true" aria-describedby="apply-note" data-key="apply">${t('fixes.applyPreview')}</button>`}
              ${hiddenPicked > 0 ? html`<p class="hint">${hiddenPicked === 1 ? t('fixes.search.hiddenOne') : t('fixes.search.hidden', { n: hiddenPicked })}</p>` : ''}
              <p class="hint" id="apply-note">${s.real
                ? t('fixes.applyNote')
                : t('fixes.previewNote')}</p>`}
        </div>
      </aside>
    </div>`;
}
