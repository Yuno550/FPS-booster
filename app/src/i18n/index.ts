// Translations. t('settings.title') gives the text in the picked language,
// or English when that language doesn't have it yet.
import { en, TextKey } from './en.js';

type Texts = Partial<Record<TextKey, string>>;

/** Add a language here after making its file (see CONTRIBUTING.md). */
export const languages: { code: string; name: string; texts: Texts }[] = [
  { code: 'en', name: 'English', texts: en },
];

let current: Texts = en;

/** How numbers and dates are written. English for now; it goes with the
 *  language when another one is added. */
export let LOCALE = 'en-US';

export function setLanguage(code: string): void {
  current = languages.find((l) => l.code === code)?.texts ?? en;
  LOCALE = current === en ? 'en-US' : code;
}

/** Fills {name}-style blanks in `text` from `vars`. A blank with no value
 *  stays as it is. */
export function fillBlanks(text: string, vars: Record<string, string | number>): string {
  // Only the caller's own values: `in` would also find names every object
  // has, like {constructor}, and put JavaScript's own code in the text.
  return text.replace(/\{(\w+)\}/g, (all, name: string) => (Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : all));
}

/** The text for `key`, with {name}-style blanks filled from `vars`. */
export function t(key: TextKey, vars: Record<string, string | number> = {}): string {
  return fillBlanks(current[key] ?? en[key], vars);
}
