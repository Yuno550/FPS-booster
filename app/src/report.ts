// "Copy my report": the scan as plain text, for bug reports. It holds what a
// helper needs to reproduce a problem (PC type, Windows, CPU, GPU, RAM and
// every check) and leaves out the PC's name.
import { APP_VERSION } from './version.js';
import type { AppState } from './types.js';

const statusWord = { good: 'OK', warn: 'Could be better', bad: 'Problem', info: 'Info' } as const;

export function buildReport(s: AppState): string {
  const hide = (text: string): string =>
    s.pc.name && s.pc.name !== '…' ? text.split(s.pc.name).join('[PC name]') : text;
  const lines = [
    `FrameForge ${APP_VERSION}${s.real ? '' : ' (preview, sample data)'}`,
    `PC type: ${s.pc.kind}`,
    `Windows: ${s.pc.os}`,
    `CPU: ${s.pc.cpu}`,
    `GPU: ${s.pc.gpu}`,
    `RAM: ${s.pc.ram}`,
    `Storage: ${s.pc.storage}`,
    `Run as administrator: ${s.isAdmin ? 'yes' : 'no'}`,
    `Score: ${s.lastScan.score}/100`,
  ];
  if (s.presets) {
    lines.push(`GPU preset on: ${s.presets.presets.find((p) => p.id === s.presets?.applied)?.name ?? 'none'}`);
  }
  lines.push('', 'Checks:');
  for (const c of s.scan.found) {
    lines.push(`- ${c.area}: ${statusWord[c.status]}. ${c.detail}${c.penalty > 0 ? ` (-${c.penalty})` : ''}`);
  }
  return hide(lines.join('\n'));
}
