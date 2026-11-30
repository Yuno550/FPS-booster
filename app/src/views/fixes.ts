// Fixes: plain groups instead of a filter.
//   Recommended     = safe, and you can undo them. Picked for you.
//   Optional        = read first. You decide.
//   Clean up        = frees space by deleting files, with each one's size.
//                     Never fps, never undoable, never picked for you.
//   Try it and test = helps some PCs and hurts others. Never picked for you.
//   Do it yourself  = the app explains, you make the change (BIOS, drivers).
// Risky changes are never applied by the app.
import { t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { shownFixes, shownScore, sizeWords } from '../format.js';
import { toggle } from '../components/controls.js';
import { previewButton, previewList } from '../components/preview.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Fix } from '../types.js';

/** The fixes on the Clean up card, in the order the Rust side lists them
 *  (cleanup::CLEANUP_FIXES). */
export const CLEANUP_FIXES = ['temp', 'shader-cache', 'crash-dumps', 'recycle-bin'];
const isCleanup = (f: Fix): boolean => CLEANUP_FIXES.includes(f.id);

function meta(f: Fix): SafeHtml {
  const bits: string[] = [];
  // Points only where a check took them off; disk cleanups free space; the
  // rest don't move the score, and we don't promise they will.
  bits.push(f.gain === 1 ? t('fixes.gainOne') : f.gain > 0 ? t('fixes.gain', { n: f.gain }) : isCleanup(f) ? t('fixes.freesSpace') : t('fixes.noPoints'));
  bits.push(f.undoable ? t('fixes.canUndo') : t('fixes.cantUndo'));
  if (f.needsAdmin) bits.push(t('fixes.needsAdmin'));
  return html`<p class="row-meta">${bits.join(' · ')}${f.risk === 'risky' ? html` · <span class="text-orange">${t('fixes.risky')}</span>` : ''}${f.restart
    ? html` · <span class="tag tag-restart">${restartBadge(f.restart)}</span>`
    : ''}</p>`;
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

function fixRow(s: AppState, f: Fix): SafeHtml {
  return html`
    <li class="row row-top">
      <div class="row-text">
        <p class="row-title">${f.title}${f.bytes ? html` <span class="tag tag-size">${sizeWords(f.bytes)}</span>` : ''}</p>
        <p class="row-sub">${f.why}</p>
        ${f.howTo ? html`<p class="row-how"><strong>${t('fixes.how')}</strong> ${f.howTo}</p>` : ''}
        ${meta(f)}
        ${f.trial ? html`<p class="row-how">${trialNote(f)}</p>` : ''}
        ${appList(s, f)}
        ${taskList(s, f)}
        ${recycleConfirm(s, f)}
        ${preview(s, f)}
      </div>
      ${f.infoOnly ? '' : toggle({ on: f.selected, label: f.title, action: 'toggleFix', arg: f.id, key: `fix-${f.id}` })}
    </li>`;
}

/** Why a trial is under "Try it and test", and what to do about it. */
function trialNote(f: Fix): string {
  const caveat = f.id === 'hags' ? t('fixes.trial.hags') : t('fixes.trial.depends');
  return `${caveat} ${t('fixes.trial.test')}`;
}

/** "What will this change?" under a fix FrameForge applies. */
function preview(s: AppState, f: Fix): SafeHtml {
  if (f.infoOnly || !f.changes?.length) return html``;
  const open = s.openPreview.includes(`fix-${f.id}`);
  return html`${previewButton(`fix-${f.id}`, open)}${open ? previewList(`fix-${f.id}`, f.changes, f.restart) : ''}`;
}

function group(s: AppState, id: string, title: string, note: string, fixes: Fix[]): SafeHtml {
  if (fixes.length === 0) return html``;
  return html`
    <section class="group" aria-labelledby="${id}">
      <h2 class="group-title" id="${id}">${title}</h2>
      <p class="group-note">${note}</p>
      <ul class="list">${fixes.map((f) => fixRow(s, f))}</ul>
    </section>`;
}

/** Fixes FrameForge can apply that would change something. Same rule as
 *  applyFixes: "Startup apps" with no app ticked, "Scheduled tasks" with no
 *  task ticked, or the Recycle Bin without the second box ticked for the
 *  size shown, does nothing, so it's left out. Home counts from this list
 *  too, so the two screens agree. */
export function fixesThatDoSomething(fixes: Fix[], recycleOk?: number): Fix[] {
  const noStartupApps = !fixes.find((f) => f.id === 'startup')?.apps?.some((a) => a.selected);
  const noTasks = !fixes.find((f) => f.id === 'sched-tasks')?.tasks?.some((task) => task.selected);
  const bin = fixes.find((f) => f.id === 'recycle-bin');
  const noRecycleOk = !bin?.bytes || recycleOk !== bin.bytes;
  return fixes.filter((f) => !f.infoOnly && !(f.id === 'startup' && noStartupApps) && !(f.id === 'sched-tasks' && noTasks) && !(f.id === 'recycle-bin' && noRecycleOk));
}

/** The Clean up card: a row per cleanup with its size, and what the ticked
 *  ones free in all. */
function cleanupGroup(s: AppState, fixes: Fix[], picked: Fix[]): SafeHtml {
  const rows = CLEANUP_FIXES.map((id) => fixes.find((f) => f.id === id)).filter((f): f is Fix => !!f && !f.infoOnly);
  if (rows.length === 0) return html``;
  const free = picked.filter(isCleanup).reduce((sum, f) => sum + (f.bytes ?? 0), 0);
  return html`
    <section class="group" aria-labelledby="g-clean">
      <h2 class="group-title" id="g-clean">${t('fixes.group.clean')}</h2>
      <p class="group-note">${t('fixes.group.cleanNote')}</p>
      <p class="group-note"><strong>${free > 0 ? t('fixes.clean.free', { size: sizeWords(free) }) : t('fixes.clean.none')}</strong></p>
      <ul class="list">${rows.map((f) => fixRow(s, f))}</ul>
    </section>`;
}

export function renderFixes(s: AppState): SafeHtml {
  const fixes = shownFixes(s);
  const picked = fixesThatDoSomething(fixes, s.recycleOk).filter((f) => f.selected);
  // Capped the same way as Home, from the score the ring shows.
  const gain = Math.min(100 - shownScore(s), picked.reduce((sum, f) => sum + f.gain, 0));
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

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${t('fixes.title')}</h1>
        <p class="lead">${t('fixes.lead')}</p>
      </div>
    </header>

    <div class="split">
      <div class="split-main">
        ${group(s, 'g-rec', t('fixes.group.rec'), t('fixes.group.recNote'), fixes.filter((f) => f.risk === 'safe' && !f.infoOnly && !f.trial && !isCleanup(f)))}
        ${group(s, 'g-opt', t('fixes.group.opt'), t('fixes.group.optNote'), fixes.filter((f) => f.risk !== 'safe' && !f.infoOnly && !f.trial && !isCleanup(f)))}
        ${cleanupGroup(s, fixes, picked)}
        ${group(s, 'g-try', t('fixes.group.try'), t('fixes.group.tryNote'), fixes.filter((f) => f.trial && !f.infoOnly))}
        ${group(s, 'g-diy', t('fixes.group.diy'), t('fixes.group.diyNote'), fixes.filter((f) => f.infoOnly))}
      </div>

      <aside class="split-side" aria-labelledby="plan-title">
        <div class="side-card">
          <p class="card-title" id="plan-title">${t('fixes.plan')}</p>
          ${picked.length === 0
            ? html`<p class="card-value">${t('fixes.plan.none')}</p><p class="card-sub">${t('fixes.plan.noneSub')}</p>`
            : html`
              <p class="card-value">${picked.length === 1 ? t('fixes.plan.one') : t('fixes.plan.many', { n: picked.length })}</p>
              <p class="card-sub">${gain === 1 ? t('fixes.gainOne') : t('fixes.gain', { n: gain })}</p>
              <ul class="plan-list">${picked.map((f) => html`<li>${f.title}${f.restart ? html` <span class="tag tag-restart">${restartBadge(f.restart)}</span>` : ''}</li>`)}</ul>
              ${s.real
                ? html`<button class="btn btn-primary btn-block" data-action="applyFixes" aria-describedby="apply-note" data-key="apply"
                    ${blocked ? html`aria-disabled="true"` : ''}>${applying ? t('fixes.applying') : picked.length === 1 ? t('fixes.applyOne') : t('fixes.applyMany')}</button>`
                : html`<button class="btn btn-primary btn-block" aria-disabled="true" aria-describedby="apply-note" data-key="apply">${picked.length === 1 ? t('fixes.applyOne') : t('fixes.applyMany')}</button>`}
              <p class="hint" id="apply-note">${s.real
                ? t('fixes.applyNote')
                : t('fixes.previewNote')}</p>`}
        </div>
      </aside>
    </div>`;
}
