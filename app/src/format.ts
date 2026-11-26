// Turning numbers and dates into friendly text.
import { t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { CheckStatus, Risk, Settings } from './types.js';

/** One plain sentence about the score, the way a person would say it. */
export function scoreLabel(score: number): string {
  if (score >= 90) return t('score.tuned');
  if (score >= 75) return t('score.good');
  if (score >= 55) return t('score.faster');
  return t('score.needsFixes');
}

/** The score's color: blue is good, orange is so-so, pink needs work. */
export function scoreTone(score: number): 'blue' | 'orange' | 'pink' {
  if (score >= 75) return 'blue';
  if (score >= 55) return 'orange';
  return 'pink';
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
  if (minutes < 1) return t('time.justNow');
  if (minutes < 60) return t('time.minutes', { n: minutes });
  const hours = Math.round(minutes / 60);
  if (hours < 24) return t('time.hours', { n: hours });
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

const riskKeys: Record<Risk, TextKey> = { safe: 'risk.safe', moderate: 'risk.moderate', risky: 'risk.risky' };
const statusKeys: Record<CheckStatus, TextKey> = { good: 'status.good', warn: 'status.warn', bad: 'status.bad', info: 'status.info' };

/** A fix's risk in words, like "Safe". */
export function riskText(risk: Risk): string {
  return t(riskKeys[risk]);
}

/** A check's result in words, like "Could be better". */
export function statusText(status: CheckStatus): string {
  return t(statusKeys[status]);
}
