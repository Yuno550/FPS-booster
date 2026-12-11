// "Copy my report": the scan as plain text, for bug reports. It holds what a
// helper needs to reproduce a problem (PC type, Windows, CPU, GPU, RAM and
// every check) and leaves out the PC's name.
import { APP_VERSION } from './version.js';
import { shownScore } from './format.js';
import { isWindowsVersion } from './winUpdates.js';
import type { AppState, Check } from './types.js';

const statusWord = { good: 'OK', warn: 'Could be better', bad: 'Problem', info: 'Info', unknown: "Couldn't verify" } as const;
const stateWord = { on: 'on', off: 'off', unknown: 'not verified' } as const;

export function buildReport(s: AppState): string {
  // Swap the PC name for a placeholder in text read from the PC. It only
  // matches whole words, and the app's own labels (like "Gaming laptop")
  // are left alone, so a PC called "Gaming" doesn't mangle them.
  const name = s.pc.name?.trim() ?? '';
  // Any C:\Users\name\ folder loses its user name too, in any case.
  const hide = (text: string): string => {
    const noUser = text.replace(/([A-Za-z]:\\Users\\)[^\\/\r\n]+/gi, '$1[user]');
    if (name.length < 2 || name === '…') return noUser;
    const safe = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return noUser.replace(new RegExp(`(^|[^\\w-])${safe}(?![\\w-])`, 'gi'), '$1[PC name]');
  };
  const lines = [
    `TweakHawk ${APP_VERSION}${s.real ? '' : ' (preview, sample data)'}`,
    `PC type: ${s.pc.kind}`,
    `Windows: ${hide(s.pc.os)}${isWindowsVersion(s.pc.windows) ? ` (build ${s.pc.windows})` : ''}`,
    `CPU: ${hide(s.pc.cpu)}`,
    `GPU: ${hide(s.pc.gpu)}`,
    `RAM: ${hide(s.pc.ram)}`,
    `Storage: ${hide(s.pc.storage)}`,
    `Run as administrator: ${s.isAdmin ? 'yes' : 'no'}`,
    `Score: ${s.lastScan.score}/100${shownScore(s) !== s.lastScan.score ? ` (${shownScore(s)} without ignored checks)` : ''}`,
  ];
  if (s.presets) {
    lines.push(`GPU preset on: ${s.presets.presets.find((p) => p.id === s.presets?.applied)?.name ?? 'none'}`);
  }
  lines.push('', 'Checks:');
  const ignored = new Set(s.settings.ignoredChecks);
  // Each check says what it found, the setting's state when it has one, and
  // how it was read, so a helper can tell "off" from "couldn't verify".
  const extra = (c: Check): string => {
    const bits = [];
    if (c.state) bits.push(`state: ${stateWord[c.state.kind]}`);
    if (c.source) bits.push(`checked: ${hide(c.source)}`);
    if (ignored.has(c.area)) bits.push('ignored');
    return bits.length ? ` [${bits.join('; ')}]` : '';
  };
  for (const c of s.scan.found) {
    lines.push(`- ${c.area}: ${statusWord[c.status]}. ${hide(c.detail)}${c.penalty > 0 ? ` (-${c.penalty})` : ''}${extra(c)}`);
  }
  return lines.join('\n');
}
