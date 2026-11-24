// "Copy my report": the scan as plain text, for bug reports. It holds what a
// helper needs to reproduce a problem (PC type, Windows, CPU, GPU, RAM and
// every check) and leaves out the PC's name.
import { APP_VERSION } from './version.js';
import type { AppState } from './types.js';

const statusWord = { good: 'OK', warn: 'Could be better', bad: 'Problem', info: 'Info' } as const;

export function buildReport(s: AppState): string {
  // Swap the PC name for a placeholder in text read from the PC. It only
  // matches whole words, and the app's own labels (like "Gaming laptop")
  // are left alone, so a PC called "Gaming" doesn't mangle them.
  const name = s.pc.name?.trim() ?? '';
  const hide = (text: string): string => {
    if (name.length < 3 || name === '…') return text;
    const safe = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return text.replace(new RegExp(`(^|[^\\w-])${safe}(?![\\w-])`, 'g'), '$1[PC name]');
  };
  const lines = [
    `FrameForge ${APP_VERSION}${s.real ? '' : ' (preview, sample data)'}`,
    `PC type: ${s.pc.kind}`,
    `Windows: ${hide(s.pc.os)}`,
    `CPU: ${hide(s.pc.cpu)}`,
    `GPU: ${hide(s.pc.gpu)}`,
    `RAM: ${hide(s.pc.ram)}`,
    `Storage: ${hide(s.pc.storage)}`,
    `Run as administrator: ${s.isAdmin ? 'yes' : 'no'}`,
    `Score: ${s.lastScan.score}/100`,
  ];
  if (s.presets) {
    lines.push(`GPU preset on: ${s.presets.presets.find((p) => p.id === s.presets?.applied)?.name ?? 'none'}`);
  }
  lines.push('', 'Checks:');
  for (const c of s.scan.found) {
    lines.push(`- ${c.area}: ${statusWord[c.status]}. ${hide(c.detail)}${c.penalty > 0 ? ` (-${c.penalty})` : ''}`);
  }
  return lines.join('\n');
}
