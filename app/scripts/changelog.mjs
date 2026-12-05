// Reads ../CHANGELOG.md and writes src/changelog.ts, so Settings > Updates
// and what's new can show what changed in each version without reading any
// file or going online. Stops the build with a clear message if the
// changelog's layout is off.
//
// The layout it expects (Keep a Changelog, with our own section names):
//   ## [0.2.0] - 2027-01-10          (or "- Unreleased")
//   A short paragraph about the version (optional).
//   ### New | ### Bug fixes | ### Quality of life | ### Known limits
//   #### A group name (optional, inside a section)
//   - One change. **Bold words** stay bold. `code` shows as plain text.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const KINDS = [
  [/^new\b/i, 'new'],
  [/^(bug )?fix/i, 'fixed'],
  [/^quality of life\b/i, 'qol'],
  [/^known limits?\b/i, 'limits'],
];

const out = join('src', 'changelog.ts');
const lines = readFileSync(join('..', 'CHANGELOG.md'), 'utf8').replace(/\r\n/g, '\n').split('\n');
const problems = [];
const versions = [];
let version = null;
let section = null;
let group = null;
let item = null;

/** "Plain **bold** and `code`" -> [{ text, bold }], with no markdown left. */
function parts(text) {
  const out = [];
  for (const [i, piece] of text.replace(/`([^`]*)`/g, '$1').split('**').entries()) {
    if (piece) out.push({ text: piece, bold: i % 2 === 1 });
  }
  return out;
}

lines.forEach((raw, n) => {
  const line = raw.trimEnd();
  const at = `CHANGELOG.md line ${n + 1}`;
  let m;
  if ((m = line.match(/^## \[([^\]]+)\] - (.+)$/))) {
    const date = m[2].trim();
    if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/.test(m[1])) problems.push(`${at}: "${m[1]}" isn't a version like 0.2.0 or 0.2.0-beta.1`);
    if (date !== 'Unreleased' && !/^\d{4}-\d{2}-\d{2}$/.test(date)) problems.push(`${at}: the date should be YYYY-MM-DD or Unreleased`);
    version = { version: m[1], date: date === 'Unreleased' ? '' : date, summary: '', sections: [] };
    versions.push(version);
    section = group = item = null;
    return;
  }
  if (!version) return;
  if ((m = line.match(/^### (.+)$/))) {
    const kind = KINDS.find(([re]) => re.test(m[1].trim()))?.[1];
    if (!kind) problems.push(`${at}: "### ${m[1]}" should be New, Bug fixes, Quality of life or Known limits`);
    section = { kind: kind ?? 'new', groups: [] };
    version.sections.push(section);
    group = item = null;
    return;
  }
  if ((m = line.match(/^#### (.+)$/))) {
    if (!section) { problems.push(`${at}: a #### group needs a ### section above it`); return; }
    group = { title: m[1].trim(), items: [] };
    section.groups.push(group);
    item = null;
    return;
  }
  if ((m = line.match(/^- (.+)$/))) {
    if (!section) { problems.push(`${at}: a change needs a ### section above it`); return; }
    if (!group) { group = { title: '', items: [] }; section.groups.push(group); }
    item = m[1].trim();
    group.items.push(item);
    return;
  }
  if (/^\s{2,}\S/.test(line) && item !== null) {
    // A change that runs on to a second line.
    group.items[group.items.length - 1] = `${group.items[group.items.length - 1]} ${line.trim()}`;
    return;
  }
  if (line.trim() === '') { item = null; return; }
  if (!section && !line.startsWith('#')) {
    version.summary = `${version.summary} ${line.trim()}`.trim();
    return;
  }
  problems.push(`${at}: couldn't place this line: "${line.slice(0, 60)}"`);
});

if (versions.length === 0) problems.push('CHANGELOG.md has no "## [version] - date" sections');
for (const v of versions) {
  if (v.sections.length === 0) problems.push(`${v.version} has no ### sections`);
  for (const s of v.sections) {
    for (const g of s.groups) {
      for (const i of g.items) {
        if (/<|https?:/i.test(i)) problems.push(`${v.version}: keep links and < out of changes: "${i.slice(0, 60)}"`);
        if (i.length > 400) problems.push(`${v.version}: a change is over 400 characters: "${i.slice(0, 60)}"`);
      }
    }
  }
}
if (problems.length > 0) {
  console.error('CHANGELOG.md needs fixing:\n- ' + problems.join('\n- '));
  process.exit(1);
}

const data = versions.map((v) => ({
  version: v.version,
  date: v.date,
  summary: v.summary,
  sections: v.sections.map((s) => ({
    kind: s.kind,
    groups: s.groups.map((g) => ({ title: g.title, items: g.items.map(parts) })),
  })),
}));

writeFileSync(out, `// Made by scripts/changelog.mjs from CHANGELOG.md. Don't edit by hand.
import type { ChangelogVersion } from './types.js';

export const changelog: ChangelogVersion[] = ${JSON.stringify(data, null, 2)};
`);
console.log(`Read ${versions.length} version${versions.length === 1 ? '' : 's'} from CHANGELOG.md`);
