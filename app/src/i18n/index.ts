// Translations. t('settings.title') gives the text in the picked language,
// or English when that language doesn't have it yet.
import { en, TextKey } from './en.js';

type Texts = Partial<Record<TextKey, string>>;

/** Add a language here after making its file (see CONTRIBUTING.md). */
export const languages: { code: string; name: string; texts: Texts }[] = [
  { code: 'en', name: 'English', texts: en },
];

let current: Texts = en;

export function setLanguage(code: string): void {
  current = languages.find((l) => l.code === code)?.texts ?? en;
}

/** The text for `key`, with {name}-style blanks filled from `vars`. */
export function t(key: TextKey, vars: Record<string, string | number> = {}): string {
  const text = current[key] ?? en[key];
  return text.replace(/\{(\w+)\}/g, (all, name: string) => (name in vars ? String(vars[name]) : all));
}
