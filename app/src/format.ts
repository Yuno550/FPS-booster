// Turning numbers and dates into friendly text.
import type { CheckStatus, Risk, Settings } from './types.js';

export function scoreLabel(score: number): string {
  if (score >= 90) return 'Tuned up';
  if (score >= 75) return 'Running well';
  if (score >= 55) return 'Room to boost';
  return 'Needs work';
}

export function temp(celsius: number, unit: Settings['tempUnit']): string {
  const value = unit === 'F' ? celsius * 9 / 5 + 32 : celsius;
  return `${Math.round(value)}°${unit}`;
}

export function percentChange(before: number, after: number): string {
  const pct = ((after - before) / before) * 100;
  return `${pct >= 0 ? '+' : ''}${Math.round(pct)}%`;
}

/** "just now", "12 min ago", "3 h ago", or a date like "Nov 20". */
export function timeAgo(iso: string, now = new Date()): string {
  const then = new Date(iso);
  const minutes = Math.round((now.getTime() - then.getTime()) / 60000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return shortDate(iso);
}

export function shortDate(iso: string): string {
  return new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
}

export function dateTime(iso: string): string {
  return new Date(iso).toLocaleString('en-US', {
    month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit',
  });
}

export const riskText: Record<Risk, string> = { safe: 'Safe', moderate: 'Moderate', risky: 'Risky' };
export const statusText: Record<CheckStatus, string> = { good: 'Good', warn: 'Could be better', bad: 'Costing fps', info: 'Info' };
