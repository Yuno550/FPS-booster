// Checks the text in src/i18n/en.ts against the code that uses it:
//   - every t('key') names a key that exists,
//   - every key is used somewhere,
//   - each t() call passes exactly the {blanks} its text has,
//   - every blank is written {name}, with nothing else in the braces,
//   - the screens have no English left outside i18n.
// It reads the TypeScript source, so it needs no browser.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';

const dist = process.argv[2];
const { en } = await import(`${dist}/js/i18n/en.js`);
const src = resolve('src');

function files(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name);
    if (e.isDirectory()) return files(p);
    return e.name.endsWith('.ts') ? [p] : [];
  });
}

const sources = files(src)
  .filter((p) => !p.startsWith(join(src, 'i18n')))
  .map((p) => ({ name: relative(src, p).replace(/\\/g, '/'), text: readFileSync(p, 'utf8').replace(/\r\n/g, '\n') }));

/** Skips a quoted string or template starting at i. Returns the index after it. */
function skipString(s, i) {
  const q = s[i];
  i++;
  while (i < s.length && s[i] !== q) {
    if (s[i] === '\\') i += 2;
    else if (q === '`' && s[i] === '$' && s[i + 1] === '{') i = skipGroup(s, i + 1);
    else i++;
  }
  return i + 1;
}

/** Skips a bracketed group starting at the opening bracket at i. */
function skipGroup(s, i) {
  let depth = 0;
  for (; i < s.length; i++) {
    const c = s[i];
    if (c === "'" || c === '"' || c === '`') { i = skipString(s, i) - 1; continue; }
    if ('([{'.includes(c)) depth++;
    else if (')]}'.includes(c) && --depth === 0) return i + 1;
  }
  throw new Error('unclosed bracket');
}

/** Splits text at its top-level commas. */
function splitTop(s) {
  const parts = [];
  let start = 0;
  for (let i = 0; i < s.length;) {
    const c = s[i];
    if (c === "'" || c === '"' || c === '`') i = skipString(s, i);
    else if ('([{'.includes(c)) i = skipGroup(s, i);
    else if (c === ',') { parts.push(s.slice(start, i)); start = ++i; }
    else i++;
  }
  parts.push(s.slice(start));
  return parts.map((p) => p.trim()).filter(Boolean);
}

/** Every t(...) call in a file: the keys its first argument can be, and the
 *  names it passes, or null when it passes none. */
function calls(text) {
  const out = [];
  const re = /(?<![\w.$])t\(/g;
  for (let m; (m = re.exec(text));) {
    const open = m.index + 1;
    const args = splitTop(text.slice(open + 1, skipGroup(text, open) - 1));
    // Quoted words in a comparison (verdict === 'better') aren't keys.
    const keys = [...(args[0] ?? '').matchAll(/(?<![=!]==\s*)'([\w.]+)'/g)].map((k) => k[1]);
    let names = null;
    if (args[1]) {
      assert.ok(args[1].startsWith('{'), `t() blanks must be an object literal: ${args[1].slice(0, 40)}`);
      names = splitTop(args[1].slice(1, -1)).map((p) => p.split(':')[0].trim());
    }
    out.push({ keys, names, at: text.slice(0, m.index).split('\n').length });
  }
  return out;
}

const blanks = (text) => [...text.matchAll(/\{(\w+)\}/g)].map((b) => b[1]).sort();
const keys = Object.keys(en);

// 1. Blanks are written {name}, and braces aren't used for anything else.
for (const k of keys) {
  const stray = en[k].replace(/\{\w+\}/g, '');
  assert.ok(!/[{}]/.test(stray), `${k} has a brace that isn't a {name} blank: ${en[k]}`);
}

// 2. Every call names real keys and passes exactly the blanks its text has.
const inCalls = new Set();
let checked = 0;
for (const f of sources) {
  for (const c of calls(f.text)) {
    for (const k of c.keys) {
      assert.ok(k in en, `${f.name}:${c.at} uses t('${k}'), which en.ts doesn't have`);
      inCalls.add(k);
      const want = blanks(en[k]);
      const got = [...new Set(c.names ?? [])].sort();
      // A call with two possible keys passes the blanks of both, so each
      // key only needs its own blanks to be among them.
      if (c.keys.length > 1) {
        for (const b of want) assert.ok(got.includes(b), `${f.name}:${c.at} t('${k}') needs {${b}}`);
      } else {
        assert.deepEqual(got, [...new Set(want)].sort(), `${f.name}:${c.at} t('${k}') passes ${got.join(', ') || 'nothing'}, its text has ${want.join(', ') || 'no blanks'}`);
      }
      checked++;
    }
  }
}
assert.ok(checked > 400, `only ${checked} t() calls found, the scan may be broken`);

// 3. Every key is used. Keys looked up through a map (like a badge per
//    result) appear as plain strings, and are called with no blanks.
const all = sources.map((f) => f.text).join('\n');
for (const k of keys) {
  assert.ok(all.includes(`'${k}'`), `${k} is in en.ts but nothing uses it`);
  if (!inCalls.has(k)) assert.deepEqual(blanks(en[k]), [], `${k} is only used through a map, so its blanks never get filled`);
}

// 4. No English left in the screens. Sample data and names (like a graphics
//    card) are fine, so only sentences and button-like text count.
const screens = sources.filter((f) => /^(views|components)\//.test(f.name) || f.name === 'main.ts' || f.name === 'actions.ts');
const allowed = new Set(['NVIDIA GeForce RTX 3060', 'NVIDIA GeForce RTX 4060 Laptop GPU']);
for (const f of screens) {
  f.text.split('\n').forEach((line, i) => {
    const code = line.trim();
    if (code.startsWith('//') || code.startsWith('*') || code.startsWith('/*') || code.startsWith('import ')) return;
    const where = `${f.name}:${i + 1}`;
    // Text between tags, like <p>Some words</p>.
    for (const m of line.matchAll(/>\s*([A-Za-z][^<>$]*)</g)) {
      assert.ok(!/[A-Za-z]{2,} [A-Za-z]{2,}/.test(m[1]), `${where} has English in the page: "${m[1].trim()}"`);
    }
    // Labels and placeholders.
    for (const m of line.matchAll(/(?:aria-label|placeholder|title)="([^"$]*[A-Za-z]{2}[^"$]*)"/g)) {
      assert.fail(`${where} has an English attribute: "${m[1]}"`);
    }
    // Quoted sentences in code, like 'Nothing to undo'.
    for (const m of line.matchAll(/'((?:[^'\\]|\\.)*)'|"([^"]*)"/g)) {
      const s = m[1] ?? m[2];
      if (allowed.has(s) || s.includes('\\\\')) continue;
      assert.ok(!/^[A-Z][A-Za-z']* [a-z]/.test(s), `${where} has English outside i18n: "${s}"`);
    }
  });
}

// 5. The per-game health line has a word for every state the backend sends
//    (core/src/game_health.rs), and none uses an em dash.
for (const k of ['on', 'off', 'normal', 'eco', 'notRunning', 'none', 'flags', 'unknown', 'gameMode', 'efficiency', 'compat', 'label', 'loading', 'error', 'ecoHint']) {
  const key = `health.${k}`;
  assert.ok(key in en, `en.ts has ${key}`);
  assert.ok(!en[key].includes('—'), `${key} has no em dash`);
}

// 6. Every language file. Each one is in the list, names only keys en.ts
//    has, keeps exactly the {blanks} of the English text, has no stray
//    brace and no empty text. A key it leaves out shows in English, so
//    those are only counted, unless I18N_STRICT=1 asks for every key.
const { languages, languageFor, direction } = await import(`${dist}/js/i18n/index.js`);
const codes = languages.map((l) => l.code);
assert.equal(new Set(codes).size, codes.length, 'a language code is listed twice');
assert.equal(new Set(languages.map((l) => l.name)).size, codes.length, 'a language name is listed twice');
assert.equal(codes[0], 'en', 'English comes first: it is the fallback');
const langFiles = readdirSync(join(src, 'i18n')).filter((f) => f.endsWith('.ts') && f !== 'en.ts' && f !== 'index.ts').map((f) => f.slice(0, -3));
for (const f of langFiles) assert.ok(codes.includes(f), `i18n/${f}.ts isn't in the language list`);
for (const l of languages) {
  assert.deepEqual(Intl.getCanonicalLocales(l.locale).length, 1, `${l.code} has a bad locale ${l.locale}`);
  if (l.code !== 'en') {
    assert.ok(langFiles.includes(l.code), `${l.code} is listed but i18n/${l.code}.ts is missing`);
    assert.equal(typeof l.load, 'function', `${l.code} has no file to load`);
  }
}
assert.equal(languageFor('xx').code, 'en', 'an unknown code falls back to English');
for (const c of ['ar', 'ur']) assert.equal(direction(c), 'rtl', `${c} is written right to left`);
assert.equal(direction('en'), 'ltr', 'English is written left to right');

const strict = process.env.I18N_STRICT === '1';
const gaps = [];
for (const l of languages.filter((x) => x.load)) {
  const texts = await l.load();
  for (const [k, v] of Object.entries(texts)) {
    assert.ok(k in en, `${l.code}.ts has ${k}, which en.ts doesn't have`);
    assert.equal(typeof v, 'string', `${l.code}.ts ${k} isn't text`);
    assert.ok(v.trim() !== '', `${l.code}.ts ${k} is empty`);
    assert.ok(!/[{}]/.test(v.replace(/\{\w+\}/g, '')), `${l.code}.ts ${k} has a brace that isn't a {name} blank: ${v}`);
    assert.deepEqual(blanks(v), blanks(en[k]), `${l.code}.ts ${k} has blanks ${blanks(v).join(', ') || 'none'}, English has ${blanks(en[k]).join(', ') || 'none'}`);
  }
  const missing = keys.filter((k) => !(k in texts));
  if (missing.length) gaps.push(`${l.code} ${missing.length} (first: ${missing[0]})`);
}
if (gaps.length) {
  const note = `i18n: keys still in English: ${gaps.join('; ')}`;
  if (strict) assert.fail(note);
  console.log(note);
}

console.log(`i18n checks: ok (${keys.length} keys, ${checked} calls, ${languages.length} languages${strict ? ', strict' : ''})`);
