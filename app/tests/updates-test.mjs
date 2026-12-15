// Dec 5: auto-update and What's new. TweakHawk asks GitHub for a newer
// version once a day (or on Check now), shows it with its notes, and
// installs only on Update now. Settings lists each version's changes from
// CHANGELOG.md: New, Quality of life, Bug fixes, Known limits.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {}, setTimeout(fn) { fn(); return 1; } };
const win = { calls: [], answer: null, fail: '', installFail: '' };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push({ cmd, args });
      if (cmd === 'check_for_update') {
        if (win.fail) throw win.fail;
        return win.answer;
      }
      if (cmd === 'install_update' && win.installFail) throw win.installFail;
      return null;
    },
  },
};

const dist = process.argv[2];
const { initialState: mockState } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { whatsNew } = await import(`${dist}/js/components/whatsNew.js`);
const { changelog } = await import(`${dist}/js/changelog.js`);
const up = await import(`${dist}/js/updates.js`);
const { APP_VERSION } = await import(`${dist}/js/version.js`);
const { getState, saveSettings, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { connect } = await import(`${dist}/js/backend.js`);

const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const settingsPage = (s) => page(renderSettings({ ...s, route: 'settings', settingsArea: 'updates' }));

// --- 1. The once-a-day rule ------------------------------------------------------
{
  const s = mockState().settings;
  const now = Date.parse('2026-12-05T12:00:00Z');
  assert.equal(up.dueForCheck({ ...s, lastUpdateCheck: '' }, now), true, 'never checked');
  assert.equal(up.dueForCheck({ ...s, lastUpdateCheck: 'nonsense' }, now), true, 'broken time');
  assert.equal(up.dueForCheck({ ...s, lastUpdateCheck: '2026-12-05T11:00:00Z' }, now), false, 'an hour ago');
  assert.equal(up.dueForCheck({ ...s, lastUpdateCheck: '2026-12-04T15:00:00Z' }, now), true, '21 hours ago');
  assert.equal(up.dueForCheck({ ...s, lastUpdateCheck: '2027-01-01T00:00:00Z' }, now), true, 'a time in the future');
  assert.equal(up.dueForCheck({ ...s, checkUpdates: false, lastUpdateCheck: '' }, now), false, 'off in Settings');
}

// --- 2. Answers from the Rust side are checked before use ------------------------
{
  assert.equal(up.readCheck(null), null);
  assert.equal(up.readCheck({ configured: 'yes', current: '1' }), null);
  assert.deepEqual(up.readCheck({ configured: true, current: '0.1.0', available: null }), { configured: true, current: '0.1.0', available: null });
  assert.equal(up.readCheck({ configured: true, current: '0.1.0', available: { version: '<b>1</b>', date: '', notes: '' } }), null, 'bad version');
  const ok = up.readCheck({ configured: true, current: '0.1.0', available: { version: '0.2.0', date: 'yesterday', notes: 'x' } });
  assert.equal(ok.available.date, '', 'a date that isn\'t YYYY-MM-DD is dropped');
  assert.deepEqual(up.readProgress({ downloaded: 50, total: 200 }), { downloaded: 50, total: 200 });
  assert.deepEqual(up.readProgress({ downloaded: 50 }), { downloaded: 50, total: null });
  assert.equal(up.readProgress({ downloaded: -1, total: 2 }), null);
  assert.equal(up.percent({ downloaded: 50, total: 200 }), 25);
  assert.equal(up.percent({ downloaded: 500, total: 200 }), 100);
  assert.equal(up.percent({ downloaded: 50, total: null }), null);
  assert.deepEqual(up.noteLines('### Bug fixes\n\n- **Undo all** works\n'), ['Bug fixes', '• Undo all works']);
  assert.equal(up.noteLines(Array.from({ length: 40 }, (_, i) => `- ${i}`).join('\n')).length, 31, 'long notes are cut');
}

// --- 3. "Updated to" shows once after an update, never on a first run -----------
{
  assert.equal(up.updatedSince('', '0.2.0'), '', 'first run');
  assert.equal(up.updatedSince('0.2.0', '0.2.0'), '', 'same version');
  assert.equal(up.updatedSince('0.1.0', '0.2.0'), '0.2.0', 'updated');
  // Regression: going back to an older version showed "Updated to".
  assert.equal(up.updatedSince('0.3.0', '0.2.0'), '', 'downgrade');
  assert.equal(up.updatedSince('junk', '0.2.0'), '', 'not a version');
  assert.equal(up.updatedSince('0.1.0-beta.2', '0.1.0-beta.10'), '0.1.0-beta.10', 'beta.10 after beta.2');
  assert.equal(up.updatedSince('0.1.0-beta.1', '0.1.0'), '0.1.0', 'release after its beta');
  assert.ok(!up.isNewer('0.1.0', '0.1.0-beta.9') && up.isNewer('0.1.0-beta', '0.1.0-beta.1') && up.isNewer('0.1.0-alpha', '0.1.0-beta'));
  const s = mockState();
  s.updatedTo = '0.2.0';
  const o = page(renderHome(s));
  assert.ok(o.includes("TweakHawk was updated to 0.2.0. Here's what changed."));
  assert.ok(o.includes('data-action="openWhatsNew"'));
  assert.ok(!page(renderHome(mockState())).includes('was updated to'), 'no banner without an update');
}

// --- 4. What's new: built from CHANGELOG.md, with its sections ---------------------
{
  const md = readFileSync(resolve('..', 'CHANGELOG.md'), 'utf8');
  assert.equal(changelog[0].version, APP_VERSION, 'the newest version is this one');
  assert.ok(md.includes(`## [${APP_VERSION}]`));
  const kinds = changelog[0].sections.map((x) => x.kind);
  for (const k of ['new', 'qol', 'fixed', 'limits']) assert.ok(kinds.includes(k), `has ${k}`);
  const o = page(whatsNew());
  for (const h of ['New', 'Quality of life', 'Bug fixes', 'Known limits']) assert.ok(o.includes(`>${h}<`), h);
  assert.ok(o.indexOf('>Quality of life<') < o.indexOf('>Bug fixes<'), 'order: new, quality of life, fixes, limits');
  assert.ok(!/<a /.test(o), 'no links');
  // Text from the file is escaped, never markup.
  const fake = [{ version: '9.9.9', date: '2026-01-01', summary: '<img src=x>', sections: [{ kind: 'fixed', groups: [{ title: '', items: [[{ text: '<script>', bold: true }]] }] }] }];
  const f = whatsNew(fake).value;
  assert.ok(!f.includes('<img') && !f.includes('<script>'), 'escaped');
  assert.ok(f.includes('Version 9.9.9 (2026-01-01)'));
  const two = whatsNew([fake[0], { ...fake[0], version: '9.9.8' }]).value;
  assert.ok(two.includes('<details class="news-older">'), 'older versions fold');
}

// --- 5. Settings > Updates in the preview: a sample offer, Update now locked ---
{
  assert.equal(getState().real, false);
  actions.setSettingsArea('updates');
  assert.equal(getState().settingsArea, 'updates');
  let o = settingsPage(getState());
  assert.ok(o.includes(`You have TweakHawk ${APP_VERSION}`));
  assert.ok(o.includes('>Check for updates<'), 'the switch');
  assert.ok(o.includes("What's new"));
  actions.checkUpdates('manual');
  assert.equal(getState().update.phase, 'available');
  o = settingsPage(getState());
  assert.ok(o.includes('Version 0.1.0-beta.2 is ready'));
  assert.ok(o.includes('This is a sample.'));
  assert.ok(/data-action="installUpdate"[^>]*aria-disabled="true"/.test(o), 'Update now locked in the preview');
  actions.installUpdate();
  assert.equal(getState().update.phase, 'available', 'the preview never installs');
  assert.ok(page(renderHome(getState())).includes('TweakHawk 0.1.0-beta.2 is ready to install'), 'Home banner');
  actions.dismissUpdate();
  assert.ok(!page(renderHome(getState())).includes('is ready to install'), 'Later hides it');
  actions.toggleSetting('checkUpdates');
  assert.equal(getState().settings.checkUpdates, false, 'the switch turns it off');
  assert.equal(JSON.parse(kept.get('frameforge.settings')).checkUpdates, false, 'saved');
  actions.toggleSetting('checkUpdates');
}

// --- 6. The app: checks, errors, Game mode, and Update now ----------------------
{
  assert.equal(await connect(), true);
  update((s) => { s.real = true; s.update = { phase: 'idle', offer: null, error: '', progress: null, checkedAt: '', dismissed: false }; });
  const settle = () => new Promise((r) => setTimeout(r, 10));

  // Not set up (no key in this build).
  win.answer = { configured: false, current: APP_VERSION, available: null };
  actions.checkUpdates('manual');
  await settle();
  assert.equal(getState().update.phase, 'notSetUp');
  assert.ok(settingsPage(getState()).includes("can't update itself yet"));

  // Up to date.
  win.answer = { configured: true, current: APP_VERSION, available: null };
  actions.checkUpdates('manual');
  await settle();
  assert.equal(getState().update.phase, 'none');
  assert.ok(settingsPage(getState()).includes("You're up to date."));

  // Offline: Check now says so, the automatic check stays quiet.
  win.fail = "Couldn't reach GitHub. Check your internet connection and try again.";
  actions.checkUpdates('manual');
  await settle();
  assert.equal(getState().update.phase, 'error');
  assert.ok(settingsPage(getState()).includes("Couldn't check: Couldn't reach GitHub."));
  actions.checkUpdates('auto');
  await settle();
  assert.equal(getState().update.phase, 'idle', 'quiet');
  assert.ok(getState().settings.lastUpdateCheck !== '', 'the automatic check saves its time');
  win.fail = '';

  // A newer version.
  win.answer = { configured: true, current: APP_VERSION, available: { version: '0.2.0', date: '2026-12-20', notes: '### New\n- **Thing** added' } };
  actions.checkUpdates('auto');
  await settle();
  assert.equal(getState().update.phase, 'available');
  let o = settingsPage(getState());
  assert.ok(o.includes('Version 0.2.0 is ready (2026-12-20)'));
  assert.ok(o.includes('• Thing added'));
  assert.ok(page(renderHome(getState())).includes('TweakHawk 0.2.0 is ready to install'));

  // Not while Game mode is on.
  update((s) => { s.gameMode = true; });
  assert.ok(/data-action="installUpdate"[^>]*aria-disabled="true"/.test(settingsPage(getState())));
  win.calls.length = 0;
  actions.installUpdate();
  assert.equal(win.calls.length, 0, 'nothing asked of Windows');
  assert.equal(getState().notice.title, "Can't update right now");
  update((s) => { s.gameMode = false; s.notice = null; });

  // Not while something else runs.
  update((s) => { s.busy = 'apply'; });
  actions.installUpdate();
  assert.equal(win.calls.length, 0);
  update((s) => { s.busy = null; });

  // It fails: the offer stays, with what went wrong.
  win.installFail = "The download's signature didn't match, so it was thrown away and nothing was installed.";
  actions.installUpdate();
  assert.equal(getState().busy, 'update', 'busy while it downloads');
  assert.equal(getState().update.phase, 'installing');
  assert.deepEqual(win.calls.at(-1), { cmd: 'install_update', args: { version: '0.2.0' } }, 'installs exactly the version shown');
  await settle();
  assert.equal(getState().busy, null);
  assert.equal(getState().update.phase, 'available');
  assert.equal(getState().notice.title, "The update didn't install");
  assert.ok(getState().notice.lines[0].includes('signature'));
  win.installFail = '';

  // Progress shows while it downloads.
  update((s) => { s.update.phase = 'installing'; s.update.progress = { downloaded: 30, total: 120 }; });
  assert.ok(settingsPage(getState()).includes('Downloading… 25%'));
  update((s) => { s.update.phase = 'available'; s.update.progress = null; });

  // What's new from Home: goes to Settings > Updates and saves this version.
  update((s) => { s.updatedTo = APP_VERSION; s.route = 'home'; });
  actions.openWhatsNew();
  assert.equal(getState().route, 'settings');
  assert.equal(getState().settingsArea, 'updates');
  assert.equal(getState().updatedTo, '');
  assert.equal(JSON.parse(kept.get('frameforge.settings')).seenVersion, APP_VERSION);
}

// --- 7. The pieces the build and release rely on -----------------------------------
{
  const rust = readFileSync(resolve('src-tauri', 'src', 'updates.rs'), 'utf8');
  assert.ok(rust.includes('install_blocked'), 'Rust refuses during a change or Game mode too');
  const pub = readFileSync(resolve('src-tauri', 'updater.pub'), 'utf8');
  // A Tauri secret key is base64 of "untrusted comment: rsign encrypted secret key".
  assert.ok(!pub.includes('dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWdu'), 'no private key in the repo');
  const release = readFileSync(resolve('..', '.github', 'workflows', 'release.yml'), 'utf8');
  assert.ok(release.includes('latest.json'), 'the release makes latest.json');
  assert.ok(release.includes('tauri signer sign'), 'and signs the installer');
  assert.ok(release.includes('Put the release date there'), 'a release needs its CHANGELOG date, or What\'s new says not released yet');
}

// --- 8. The update splash plays once per version ---------------------------------------
{
  const due = (seenVersion, splashVersion, current = '0.2.0') => up.updateSplashDue({ seenVersion, splashVersion }, current);
  assert.equal(due('0.1.0', '', '0.2.0'), true, 'updated since the last start: it plays');
  assert.equal(due('0.1.0', '0.2.0', '0.2.0'), false, 'a restart after it played: it does not play again');
  assert.equal(due('0.1.0', '0.1.0', '0.2.0'), true, "the last version's splash doesn't count");
  assert.equal(due('', '', '0.2.0'), false, 'a first run is no update');
  assert.equal(due('0.2.0', '', '0.2.0'), false, 'the same version is no update');
  assert.equal(due('0.3.0', '', '0.2.0'), false, 'going back is no update');
  assert.equal(due('not a version', '', '0.2.0'), false);
  assert.equal(due('0.1.0-beta.5.1', '', '0.1.0-beta.5.2'), true, 'beta patches count');
  assert.equal(due(APP_VERSION, '', APP_VERSION), false);

  // The guard is a saved setting: it starts empty and is kept with the rest.
  assert.equal(mockState().settings.splashVersion, '');
  update((s) => { s.settings.splashVersion = '0.2.0'; });
  saveSettings();
  assert.equal(JSON.parse(kept.get('frameforge.settings')).splashVersion, '0.2.0');
  update((s) => { s.settings.splashVersion = ''; });
  saveSettings();

  // The splash's lines: New, then Quality of life, then Bug fixes; labelled
  // items before plain ones; Known limits never; long lines cut at a word.
  const p = (bold, text) => ({ bold, text });
  const entry = {
    version: '0.2.0', date: '2026-12-20', summary: '',
    sections: [
      { kind: 'limits', groups: [{ title: '', items: [[p(true, 'Limit:'), p(false, ' never shown')]] }] },
      { kind: 'fixed', groups: [{ title: '', items: [[p(true, 'Fix:'), p(false, ' a fix')]] }] },
      { kind: 'new', groups: [{ title: '', items: [[p(false, 'No new features in this patch.')]] }] },
      { kind: 'qol', groups: [{ title: '', items: [[p(true, 'Tidier:'), p(false, ' ' + 'word '.repeat(60))]] }] },
    ],
  };
  const lines = up.splashHighlights(entry);
  assert.equal(lines.length, 2, 'two labelled lines: no plain filler');
  assert.ok(lines[0].startsWith('Tidier: word'), 'a labelled line first');
  assert.ok(lines[0].length <= 110 && lines[0].endsWith('word…'), 'cut at a word');
  assert.equal(lines[1], 'Fix: a fix');
  assert.ok(!lines.some((l) => l.includes('never shown')), 'never a known limit');
  assert.deepEqual(up.splashHighlights(entry, 1), lines.slice(0, 1));
  // One labelled line: a plain one fills in after it.
  const one = { ...entry, sections: entry.sections.filter((s) => s.kind !== 'fixed') };
  assert.deepEqual(up.splashHighlights(one).slice(1), ['No new features in this patch.']);
  assert.deepEqual(up.splashHighlights(undefined), []);
  // This version has lines to show, each short enough for the card.
  const mine = up.splashHighlights(changelog.find((v) => v.version === APP_VERSION));
  assert.ok(mine.length >= 1 && mine.length <= 3, `this version's splash has lines: ${mine.length}`);
  assert.ok(mine.every((l) => l.length <= 110));
}

console.log('updates-test: ok');
