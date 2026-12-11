// Small motion helpers for render() in main.ts.
//
// The app redraws the whole page (innerHTML) on every change. That has two
// effects on motion:
//   - a CSS transition never plays, because the element that would move is
//     a new one after the redraw;
//   - a CSS animation set in styles.css alone plays again on every redraw,
//     so a click inside a dialog would make the dialog pop in again.
// So every entrance here is a one-time class that render() adds only at the
// moment it was earned (a new screen, a finished check, a dialog opening),
// and bars that change keep their old value for one frame, then ease to the
// new one. The once-a-second live numbers never redraw the page and never
// add these classes, so nothing flickers on a live tick.
//
// Everything is transform and opacity (and the ring's stroke-dashoffset),
// which the graphics card moves without redoing the page layout.
// Nothing here runs while motion is off (Reduce motion, Windows' animation
// setting, or a running game). styles.css also stops every animation then,
// so one missed check never makes anything move.

/** What render() needs from the page as it was just before a redraw. */
export interface Before {
  /** Each bar's scale (0 to 1) by its data-xk key. */
  bars: Map<string, number>;
  /** Each switch and checkbox: on or off, by data-key. */
  toggles: Map<string, boolean>;
  /** Buttons that open something, and whether they were open, by data-key. */
  expanded: Map<string, boolean>;
  /** The Fixes count in the sidebar, or '' when there's none. */
  badge: string;
  /** Where the lit sidebar tab was, or null when none was lit. */
  tab: DOMRect | null;
  /** Whether the Keep or Undo banner was showing. */
  banner: boolean;
  /** The score in the hawk's eye on Home, or null when it wasn't there. */
  score: number | null;
  /** The lifted button or Graphics mode card under the pointer, by data-key, or ''. */
  hovered: string;
}

/** A bar's scale from its data-x (a percent), kept between 0 and 1. */
export function scaleOf(el: HTMLElement): number {
  const v = Number(el.dataset.x);
  return Number.isFinite(v) ? Math.max(0, Math.min(1, v / 100)) : 0;
}

/** Reads the page before a redraw. Cheap: one pass over a few elements. */
export function readBefore(root: ParentNode): Before {
  const bars = new Map<string, number>();
  root.querySelectorAll<HTMLElement>('[data-xk]').forEach((el) => bars.set(el.dataset.xk ?? '', scaleOf(el)));
  const toggles = new Map<string, boolean>();
  root.querySelectorAll<HTMLElement>('.switch[data-key]').forEach((el) => toggles.set(el.dataset.key ?? '', el.getAttribute('aria-checked') === 'true'));
  root.querySelectorAll<HTMLInputElement>('input[type="checkbox"][data-key]').forEach((el) => toggles.set(el.dataset.key ?? '', el.checked));
  const expanded = new Map<string, boolean>();
  root.querySelectorAll<HTMLElement>('[aria-expanded][data-key]').forEach((el) => expanded.set(el.dataset.key ?? '', el.getAttribute('aria-expanded') === 'true'));
  const tabEl = root.querySelector<HTMLElement>('.sidenav .tab.is-active');
  const num = Number(root.querySelector('.hero-ring .score-number')?.textContent ?? '');
  return {
    bars,
    toggles,
    expanded,
    badge: root.querySelector('.nav-count')?.firstChild?.textContent ?? '',
    tab: tabEl ? tabEl.getBoundingClientRect() : null,
    banner: !!root.querySelector('.apply-banner'),
    score: root.querySelector('.hero-ring') && Number.isFinite(num) ? num : null,
    hovered: root.querySelector<HTMLElement>('.btn[data-key]:hover, .preset[data-key]:hover')?.dataset.key ?? '',
  };
}

/** Puts a class on an element for one entrance. The next redraw drops it. */
export function once(el: Element | null | undefined, cls: string): void {
  el?.classList.add(cls);
}

/**
 * Sets every bar to its scale. With motion on, a bar that was on the page
 * before starts where it was and eases to its new value; `grow` makes the
 * bars without an old value (a new screen, a finished check) grow from 0.
 * With motion off, they're simply set.
 */
export function applyScales(root: ParentNode, before: Before | null, animate: boolean, grow: boolean): void {
  const bars = [...root.querySelectorAll<HTMLElement>('[data-x]')];
  const moving: [HTMLElement, number][] = [];
  for (const el of bars) {
    const to = scaleOf(el);
    const key = el.dataset.xk;
    const from = key !== undefined && before?.bars.has(key) ? before.bars.get(key)! : grow ? 0 : to;
    if (animate && from !== to) {
      el.style.transition = 'none';
      el.style.transform = `scaleX(${from})`;
      moving.push([el, to]);
    } else {
      el.style.transform = `scaleX(${to})`;
    }
  }
  if (moving.length === 0) return;
  // One layout read for all of them, so the browser draws the old values
  // first. Then the CSS transition carries each bar to its new value.
  void document.body.offsetWidth;
  for (const [el, to] of moving) {
    el.style.transition = '';
    el.style.transform = `scaleX(${to})`;
  }
}

/** Switches and checkboxes that changed in this redraw get a small spring. */
export function popToggles(root: ParentNode, before: Before): void {
  root.querySelectorAll<HTMLElement>('.switch[data-key]').forEach((el) => {
    const was = before.toggles.get(el.dataset.key ?? '');
    if (was !== undefined && was !== (el.getAttribute('aria-checked') === 'true')) once(el, 'pop');
  });
  root.querySelectorAll<HTMLInputElement>('input[type="checkbox"][data-key]').forEach((el) => {
    const was = before.toggles.get(el.dataset.key ?? '');
    if (was !== undefined && was !== el.checked) once(el, 'pop');
  });
}

/**
 * A section that just opened (More details, Advanced, a preview list) eases
 * in, and the button that opened or closed it turns its arrow smoothly.
 */
export function revealOpened(root: ParentNode, before: Before): void {
  root.querySelectorAll<HTMLElement>('[aria-expanded][data-key]').forEach((el) => {
    const was = before.expanded.get(el.dataset.key ?? '');
    const now = el.getAttribute('aria-expanded') === 'true';
    if (was === now) return;
    if (was !== undefined) once(el, 'just-toggled');
    // `was` is undefined when the button wasn't there: Background noise's
    // "More details" link opens the section and goes away, and the heading
    // button that's left was never on the page closed. Only called on the
    // same screen, so a new screen's open sections don't count as opening.
    const id = el.getAttribute('aria-controls');
    if (now && id) once(root.querySelector(`#${CSS.escape(id)}`), 'just-opened');
  });
}

/**
 * The lit sidebar tab's bar and highlight slide from where the last one was.
 * The distance goes in two CSS variables, which styles.css reads.
 */
export function slideTab(root: ParentNode, before: Before): void {
  const tab = root.querySelector<HTMLElement>('.sidenav .tab.is-active');
  if (!tab || !before.tab) return;
  const now = tab.getBoundingClientRect();
  const dx = Math.round(before.tab.left - now.left);
  const dy = Math.round(before.tab.top - now.top);
  if (dx === 0 && dy === 0) return;
  tab.style.setProperty('--tab-dx', `${dx}px`);
  tab.style.setProperty('--tab-dy', `${dy}px`);
  once(tab, 'tab-slide');
}

/** Done steps on Home, kept between screens, so a step finished elsewhere pops when you come back. */
let doneSteps: boolean[] | null = null;

/** A step that just became done gets its check mark sprung in. */
export function popSteps(root: ParentNode, animate: boolean): void {
  const steps = [...root.querySelectorAll<HTMLElement>('.home-steps .step')];
  if (steps.length === 0) return;
  const now = steps.map((el) => el.classList.contains('is-done'));
  if (animate && doneSteps && doneSteps.length === now.length) {
    now.forEach((done, i) => { if (done && !doneSteps![i]) once(steps[i].querySelector('.step-n'), 'pop'); });
  }
  doneSteps = now;
}

/**
 * A redraw puts a new button in place of the one under the pointer. The new
 * one would start flat and lift again, so a button you're pointing at would
 * bob on every redraw (during a check, every few moments). This keeps the
 * new one lifted from the start: its lift doesn't ease for a moment.
 */
export function holdLift(root: ParentNode, before: Before): void {
  if (!before.hovered) return;
  const el = root.querySelector<HTMLElement>(`.btn[data-key="${CSS.escape(before.hovered)}"], .preset[data-key="${CSS.escape(before.hovered)}"]`);
  if (!el) return;
  el.classList.add('lift-held');
  window.setTimeout(() => el.classList.remove('lift-held'), 300);
}
