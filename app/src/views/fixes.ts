// Fixes: four plain groups instead of a filter.
//   Recommended     = safe, and you can undo them. Picked for you.
//   Optional        = read first. You decide.
//   Try it and test = helps some PCs and hurts others. Never picked for you.
//   Do it yourself  = the app explains, you make the change (BIOS, drivers).
// Risky changes are never applied by the app.
import { isBusy } from '../busy.js';
import { toggle } from '../components/controls.js';
import { previewButton, previewList } from '../components/preview.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Fix } from '../types.js';

function meta(f: Fix): SafeHtml {
  const bits: string[] = [];
  bits.push(f.gain > 0 ? `About +${f.gain} points` : 'Frees disk space');
  bits.push(f.undoable ? 'Can undo' : "Can't undo");
  if (f.needsAdmin) bits.push('Needs admin');
  return html`<p class="row-meta">${bits.join(' · ')}${f.risk === 'risky' ? html` · <span class="text-orange">Risky</span>` : ''}${f.restart
    ? html` · <span class="tag tag-restart">${restartBadge(f.restart)}</span>`
    : ''}</p>`;
}

/** The short badge for what a fix needs before it shows. */
export function restartBadge(restart: string): string {
  if (/restart your pc/i.test(restart)) return 'Needs reboot';
  if (/sign out/i.test(restart)) return 'Needs sign-out';
  if (/restart the game/i.test(restart)) return 'Restart the game';
  if (/windows starts/i.test(restart)) return 'Next start';
  return restart;
}

/** The startup apps under "Turn off startup apps", each with its own switch. */
function appList(s: AppState, f: Fix): SafeHtml {
  if (!f.apps || f.apps.length === 0 || !f.selected) return html``;
  return html`
    <ul class="sublist" aria-label="Startup apps to turn off">
      ${f.apps.map((a) => {
        const locked = s.real && a.needsAdmin && !s.isAdmin;
        const note = locked ? 'Installed for all users. Open FrameForge as admin to change it.' : a.usuallySafe ? 'Usually safe to turn off' : 'Only turn off if you know what it is';
        return html`
          <li>
            <div class="row-text">
              <p class="row-title">${a.name}</p>
              <p class="row-sub">${note}</p>
              ${a.command ? html`<p class="row-meta mono">${a.command}</p>` : ''}
            </div>
            ${toggle({ on: a.selected && !locked, label: `Turn off ${a.name} at startup${a.needsAdmin ? ' (all users)' : ''}`, action: 'toggleStartupApp', arg: a.id, key: `app-${a.id}`, disabled: locked })}
          </li>`;
      })}
    </ul>`;
}

function fixRow(s: AppState, f: Fix): SafeHtml {
  return html`
    <li class="row row-top">
      <div class="row-text">
        <p class="row-title">${f.title}</p>
        <p class="row-sub">${f.why}</p>
        ${f.howTo ? html`<p class="row-how"><strong>How:</strong> ${f.howTo}</p>` : ''}
        ${meta(f)}
        ${f.trial ? html`<p class="row-how">${trialNote(f)}</p>` : ''}
        ${appList(s, f)}
        ${preview(s, f)}
      </div>
      ${f.infoOnly ? '' : toggle({ on: f.selected, label: f.title, action: 'toggleFix', arg: f.id, key: `fix-${f.id}` })}
    </li>`;
}

/** Why a trial is under "Try it and test", and what to do about it. */
function trialNote(f: Fix): string {
  const caveat = f.id === 'hags'
    ? "Windows only offers it when your graphics driver supports it, and newer drivers handle it better. NVIDIA's DLSS Frame Generation needs it on."
    : 'Results depend on your PC.';
  return `${caveat} Run an fps test before and after, on the same game, and Undo if it's worse.`;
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
 *  applyFixes: "Startup apps" with no app ticked does nothing, so it's left
 *  out. Home counts from this list too, so the two screens agree. */
export function fixesThatDoSomething(fixes: Fix[]): Fix[] {
  const noStartupApps = !fixes.find((f) => f.id === 'startup')?.apps?.some((a) => a.selected);
  return fixes.filter((f) => !f.infoOnly && !(f.id === 'startup' && noStartupApps));
}

export function renderFixes(s: AppState): SafeHtml {
  const picked = fixesThatDoSomething(s.fixes).filter((f) => f.selected);
  const gain = Math.min(100 - s.lastScan.score, picked.reduce((sum, f) => sum + f.gain, 0));
  const applying = s.busy === 'apply';
  const blocked = isBusy(s);

  if (s.real && s.fixes.length === 0) {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>Fixes</h1>
          <p class="lead">${s.scan.phase === 'running' ? 'Checking your PC. Fixes show up here when it finishes.' : 'Check your PC first. The fixes it needs show up here.'}</p>
        </div>
        ${s.scan.phase === 'running' ? '' : html`<div class="head-actions"><button class="btn btn-primary" data-action="startScan" data-key="fixes-scan">Check my PC</button></div>`}
      </header>`;
  }

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>Fixes</h1>
        <p class="lead">Turn on the ones you want. We picked the safe ones for you.</p>
      </div>
    </header>

    <div class="split">
      <div class="split-main">
        ${group(s, 'g-rec', 'Recommended', 'Safe, and each one can be undone.', s.fixes.filter((f) => f.risk === 'safe' && !f.infoOnly && !f.trial))}
        ${group(s, 'g-opt', 'Optional', 'Worth a look. Read what each one does first.', s.fixes.filter((f) => f.risk !== 'safe' && !f.infoOnly && !f.trial))}
        ${group(s, 'g-try', 'Try it and test', 'These help some PCs and hurt others. Test before and after, and Undo if it feels worse.', s.fixes.filter((f) => f.trial && !f.infoOnly))}
        ${group(s, 'g-diy', 'Do it yourself', 'We explain these. You make the change, so nothing happens without you.', s.fixes.filter((f) => f.infoOnly))}
      </div>

      <aside class="split-side" aria-labelledby="plan-title">
        <div class="side-card">
          <p class="card-title" id="plan-title">Your plan</p>
          ${picked.length === 0
            ? html`<p class="card-value">Nothing picked</p><p class="card-sub">Turn on a fix to apply it.</p>`
            : html`
              <p class="card-value">${picked.length} ${picked.length === 1 ? 'fix' : 'fixes'}</p>
              <p class="card-sub">About +${gain} points</p>
              <ul class="plan-list">${picked.map((f) => html`<li>${f.title}${f.restart ? html` <span class="tag tag-restart">${restartBadge(f.restart)}</span>` : ''}</li>`)}</ul>
              ${s.real
                ? html`<button class="btn btn-primary btn-block" data-action="applyFixes" aria-describedby="apply-note" data-key="apply"
                    ${blocked ? html`aria-disabled="true"` : ''}>${applying ? 'Applying…' : `Apply ${picked.length === 1 ? 'fix' : 'fixes'}`}</button>`
                : html`<button class="btn btn-primary btn-block" aria-disabled="true" aria-describedby="apply-note" data-key="apply">Apply ${picked.length === 1 ? 'fix' : 'fixes'}</button>`}
              <p class="hint" id="apply-note">${s.real
                ? 'Your current settings are saved first, so Undo in Settings can put them back.'
                : 'Preview only. Nothing changes on your PC yet.'}</p>`}
        </div>
      </aside>
    </div>`;
}
