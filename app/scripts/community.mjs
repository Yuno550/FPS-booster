// Checks every community game guide in presets/community/ and writes them
// into src/communityGuides.ts, so they ship inside the app (FrameForge
// downloads nothing). Stops the build with a clear message if a guide is off.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = join('..', 'presets', 'community');
const out = join('src', 'communityGuides.ts');
const problems = [];
const guides = [];
const seen = new Map();

const text = (v, max) => typeof v === 'string' && v.trim().length > 0 && v.length <= max && !/[<>]|https?:/i.test(v);

for (const file of readdirSync(dir).filter((f) => f.endsWith('.json') && !f.startsWith('_')).sort()) {
  const bad = (why) => problems.push(`${file}: ${why}`);
  let g;
  try {
    g = JSON.parse(readFileSync(join(dir, file), 'utf8'));
  } catch (e) {
    bad(`isn't valid JSON (${e.message})`);
    continue;
  }
  if (!g || typeof g !== 'object' || Array.isArray(g)) {
    bad('should be one { ... } object, like _example.json');
    continue;
  }
  if (!/^[a-z0-9-]+\.json$/.test(file)) bad('file name should be lower case with dashes, like counter-strike-2.json');
  if (!text(g.game, 60)) bad('"game" is missing or too long');
  if (typeof g.exe !== 'string' || !/^[a-z0-9 ._\-+()[\]]+\.exe$/.test(g.exe)) bad('"exe" should be the program name in lower case, like cs2.exe');
  if (!text(g.author, 40)) bad('"author" is missing');
  if (typeof g.updated !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(g.updated)) bad('"updated" should be a date like 2026-11-24');
  if (!Array.isArray(g.sources) || g.sources.length === 0 || !g.sources.every((u) => typeof u === 'string' && /^https:\/\/[^\s<>"]+$/.test(u) && u.length <= 300)) {
    bad('"sources" needs at least one https:// link');
  }
  if (!Array.isArray(g.settings) || g.settings.length === 0 || g.settings.length > 30) bad('"settings" needs 1 to 30 items');
  else g.settings.forEach((s, i) => {
    if (!s || !text(s.setting, 60) || !text(s.value, 60) || !text(s.why, 200)) bad(`settings item ${i + 1} needs short "setting", "value" and "why" text, with no links`);
  });
  if (typeof g.exe === 'string' && seen.has(g.exe)) bad(`"exe" ${g.exe} already has a guide in ${seen.get(g.exe)}. Update that one instead.`);
  else if (typeof g.exe === 'string') seen.set(g.exe, file);
  const extra = Object.keys(g).filter((k) => !['game', 'exe', 'author', 'updated', 'sources', 'settings'].includes(k));
  if (extra.length) bad(`unknown fields: ${extra.join(', ')}`);
  guides.push({
    game: g.game, exe: g.exe, author: g.author, updated: g.updated, sources: g.sources,
    settings: (Array.isArray(g.settings) ? g.settings : []).map((s) => ({ setting: s?.setting, value: s?.value, why: s?.why })),
  });
}

if (problems.length > 0) {
  console.error('Community guides need fixing:\n- ' + problems.join('\n- '));
  process.exit(1);
}

writeFileSync(out, `// Made by scripts/community.mjs from presets/community/. Don't edit by hand.
import type { GameGuide } from './types.js';

export const communityGuides: GameGuide[] = ${JSON.stringify(guides, null, 2)};
`);
console.log(`Checked ${guides.length} community guide${guides.length === 1 ? '' : 's'}`);
