// Translations. t('settings.title') gives the text in the picked language,
// or English when that language doesn't have it.
import { en, TextKey, Texts } from './en.js';

/** A language the app can show. Each file in this folder (like es.ts)
 *  exports `texts`; a key it leaves out shows in English. */
export interface Language {
  code: string;
  /** Written in the language itself, so people can find theirs. */
  name: string;
  /** How numbers and dates are written. */
  locale: string;
  rtl?: boolean;
  load?: () => Promise<Texts>;
}

/** Add a language here after making its file (see CONTRIBUTING.md). A
 *  language's file loads only when someone picks it. */
export const languages: Language[] = [
  { code: 'en', name: 'English', locale: 'en-US' },
  { code: 'es', name: 'Español', locale: 'es-ES', load: () => import('./es.js').then((m) => m.texts) },
  { code: 'fr', name: 'Français', locale: 'fr-FR', load: () => import('./fr.js').then((m) => m.texts) },
  { code: 'de', name: 'Deutsch', locale: 'de-DE', load: () => import('./de.js').then((m) => m.texts) },
  { code: 'pt', name: 'Português (Brasil)', locale: 'pt-BR', load: () => import('./pt.js').then((m) => m.texts) },
  { code: 'it', name: 'Italiano', locale: 'it-IT', load: () => import('./it.js').then((m) => m.texts) },
  { code: 'nl', name: 'Nederlands', locale: 'nl-NL', load: () => import('./nl.js').then((m) => m.texts) },
  { code: 'pl', name: 'Polski', locale: 'pl-PL', load: () => import('./pl.js').then((m) => m.texts) },
  { code: 'tr', name: 'Türkçe', locale: 'tr-TR', load: () => import('./tr.js').then((m) => m.texts) },
  { code: 'ru', name: 'Русский', locale: 'ru-RU', load: () => import('./ru.js').then((m) => m.texts) },
  { code: 'uk', name: 'Українська', locale: 'uk-UA', load: () => import('./uk.js').then((m) => m.texts) },
  { code: 'ar', name: 'العربية', locale: 'ar', rtl: true, load: () => import('./ar.js').then((m) => m.texts) },
  { code: 'ur', name: 'اردو', locale: 'ur-PK', rtl: true, load: () => import('./ur.js').then((m) => m.texts) },
  { code: 'hi', name: 'हिन्दी', locale: 'hi-IN', load: () => import('./hi.js').then((m) => m.texts) },
  { code: 'bn', name: 'বাংলা', locale: 'bn-BD', load: () => import('./bn.js').then((m) => m.texts) },
  { code: 'id', name: 'Bahasa Indonesia', locale: 'id-ID', load: () => import('./id.js').then((m) => m.texts) },
  { code: 'vi', name: 'Tiếng Việt', locale: 'vi-VN', load: () => import('./vi.js').then((m) => m.texts) },
  { code: 'th', name: 'ไทย', locale: 'th-TH', load: () => import('./th.js').then((m) => m.texts) },
  { code: 'ja', name: '日本語', locale: 'ja-JP', load: () => import('./ja.js').then((m) => m.texts) },
  { code: 'ko', name: '한국어', locale: 'ko-KR', load: () => import('./ko.js').then((m) => m.texts) },
  { code: 'zh', name: '简体中文', locale: 'zh-CN', load: () => import('./zh.js').then((m) => m.texts) },
];

/** The language for a saved code, or English for one the app doesn't know. */
export function languageFor(code: string): Language {
  return languages.find((l) => l.code === code) ?? languages[0];
}

const loaded = new Map<string, Texts>([['en', en]]);
let wanted = 'en';
let current: Texts = en;

/** How numbers and dates are written: it goes with the language. */
export let LOCALE = 'en-US';

/** 'rtl' for a language written right to left, else 'ltr'. */
export function direction(code: string): 'ltr' | 'rtl' {
  return languageFor(code).rtl ? 'rtl' : 'ltr';
}

/** Switches the text to `code`. A language not loaded yet shows English
 *  until its file arrives, then `ready` runs so the screen can redraw. */
export function setLanguage(code: string, ready: () => void = () => {}): void {
  const lang = languageFor(code);
  if (lang.code === wanted) return;
  wanted = lang.code;
  const texts = loaded.get(lang.code);
  if (texts) {
    current = texts;
    LOCALE = lang.locale;
    return;
  }
  current = en;
  LOCALE = 'en-US';
  if (!lang.load) return;
  loading = lang.load().then((t) => {
    loaded.set(lang.code, t);
    if (wanted !== lang.code) return;
    current = t;
    LOCALE = lang.locale;
    ready();
  }, () => {
    // The file didn't load: stay in English, and try again next time.
    if (wanted === lang.code) wanted = 'en';
  });
}

/** The language file that is loading, if one is. */
let loading: Promise<void> = Promise.resolve();

/** Resolves once the picked language's file is in (or failed, or after
 *  `maxMs`), for text that is drawn once and not redrawn, like the splash. */
export function languageReady(maxMs = 300): Promise<void> {
  return Promise.race([loading, new Promise<void>((r) => { setTimeout(r, maxMs); })]);
}

/** Fills {name}-style blanks in `text` from `vars`. A blank with no value
 *  stays as it is. */
export function fillBlanks(text: string, vars: Record<string, string | number>): string {
  // Only the caller's own values: `in` would also find names every object
  // has, like {constructor}, and put JavaScript's own code in the text.
  return text.replace(/\{(\w+)\}/g, (all, name: string) => (Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : all));
}

/** The text for `key`, with {name}-style blanks filled from `vars`. A key
 *  the language leaves out, or leaves empty, shows in English. */
export function t(key: TextKey, vars: Record<string, string | number> = {}): string {
  return fillBlanks(current[key] || en[key], vars);
}
