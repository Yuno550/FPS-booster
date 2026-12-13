// Line icons drawn on a 24 x 24 grid. Each one is a few SVG shapes.
import { raw, SafeHtml } from './ui.js';

const paths = {
  home: '<path d="M3.5 10.5 12 3.5l8.5 7"/><path d="M5.5 9v11h13V9"/><path d="M10 20v-5.5h4V20"/>',
  chevron: '<path d="M9 5.5 15.5 12 9 18.5"/>',
  menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
  dashboard: '<rect x="3" y="3" width="7.5" height="9" rx="2"/><rect x="13.5" y="3" width="7.5" height="5" rx="2"/><rect x="13.5" y="11" width="7.5" height="10" rx="2"/><rect x="3" y="15" width="7.5" height="6" rx="2"/>',
  scan: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4.5"/><path d="M12 12l6.4-6.4"/>',
  fixes: '<path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3.5 17.5a2.1 2.1 0 0 0 3 3l5.8-5.8a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.3-.6-.6-2.3z"/>',
  benchmark: '<path d="M3 21h18"/><rect x="5" y="11" width="3.5" height="7" rx="1"/><rect x="10.25" y="6" width="3.5" height="12" rx="1"/><rect x="15.5" y="3" width="3.5" height="15" rx="1"/>',
  history: '<path d="M3.5 12a8.5 8.5 0 1 0 2.5-6"/><path d="M3 4v4h4"/><path d="M12 7.5V12l3 2"/>',
  settings: '<path d="M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1"/><circle cx="15" cy="6" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="18" r="2"/>',
  bolt: '<path d="M13.5 2.5 4.5 14h7l-1.5 7.5 9-11.5h-7z"/>',
  cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9.5" y="9.5" width="5" height="5" rx="1"/><path d="M9 2.5V6M15 2.5V6M9 18v3.5M15 18v3.5M2.5 9H6M2.5 15H6M18 9h3.5M18 15h3.5"/>',
  gpu: '<rect x="2.5" y="6" width="19" height="12" rx="2"/><circle cx="9" cy="12" r="3"/><path d="M15 10h3.5M15 14h3.5M5 18v2.5"/>',
  ram: '<rect x="3" y="7" width="18" height="9" rx="1.5"/><path d="M7 16v3M10.3 16v3M13.7 16v3M17 16v3M7 10v3M11 10v3M15 10v3"/>',
  temp: '<path d="M14 14.8V5a2 2 0 0 0-4 0v9.8a4 4 0 1 0 4 0z"/><path d="M12 11v6"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  warn: '<path d="M12 3.5 21.5 20h-19z"/><path d="M12 10v4.5M12 17.2v.3"/>',
  bad: '<circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.8v.3"/>',
  play: '<path d="M7.5 4.8v14.4L19 12z"/>',
  shield: '<path d="M12 3l7.5 3v5.5c0 4.6-3.2 8.3-7.5 9.5-4.3-1.2-7.5-4.9-7.5-9.5V6z"/><path d="M9 12l2.2 2.2L15.5 10"/>',
  undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
  lock: '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7.5a4 4 0 0 1 8 0V11"/>',
  monitor: '<rect x="2.5" y="4" width="19" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
  arrowUp: '<path d="M12 19V5M6 11l6-6 6 6"/>',
  arrowRight: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  copy: '<rect x="8.5" y="8.5" width="12" height="12" rx="2"/><path d="M15.5 8.5V5.5a2 2 0 0 0-2-2h-8a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h3"/>',
  apps: '<rect x="3" y="3" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="2"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="2"/><path d="M17.25 13.5v7.5M13.5 17.25H21"/>',
  usb: '<path d="M12 2.5v15"/><circle cx="12" cy="19" r="2"/><path d="M12 13.5 7 10.5V8"/><rect x="5.5" y="5" width="3" height="3" rx=".5"/><path d="M12 11.5l5-3V6.5"/><circle cx="17" cy="5.5" r="1.5"/><path d="M9.5 5 12 2.5 14.5 5"/>',
  mouse: '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v3.5"/>',
  keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 10h.01M9.3 10h.01M12.6 10h.01M15.9 10h.01M18.5 10h.01M6 13.5h.01M18.5 13.5h.01M9 14.5h6"/>',
  refresh: '<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 4v4.5h-4.5"/>',
  sparkle: '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M18 6l-2.5 2.5M8.5 15.5 6 18"/>',
  storage: '<rect x="3" y="3.5" width="18" height="17" rx="2"/><path d="M11 3.5v17M11 12h10M16 12v8.5"/>',
  pulse: '<path d="M2.5 12.5h4l2.5-6 4 11 2.5-5h6"/>',
  folder: '<path d="M3 6.5a2 2 0 0 1 2-2h4.2l2 2.2H19a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  drive: '<rect x="2.5" y="7" width="19" height="10" rx="2"/><path d="M6 12h6"/><circle cx="17" cy="12" r="1"/>',
  network: '<path d="M7 20V8M3.5 11.5 7 8l3.5 3.5M17 4v12M13.5 12.5 17 16l3.5-3.5"/>',
  recycle: '<path d="M8.5 7.5 11 3.5h2l2.5 4"/><path d="M17.5 10.5 20 15l-1 2h-4.5"/><path d="M9.5 17H5l-1-2 2.4-4.5"/><path d="M14 5l1.5 2.5L13 8M19.6 13.6 18.5 17l-2.8-.2M6.2 9.8l.2 2.8-2.6.8"/>',
} as const;

export type IconName = keyof typeof paths;

export function icon(name: IconName, extraClass = ''): SafeHtml {
  return raw(
    `<svg class="icon ${extraClass}" viewBox="0 0 24 24" aria-hidden="true" focusable="false" ` +
      `fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">` +
      `${paths[name]}</svg>`,
  );
}
