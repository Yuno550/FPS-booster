// Nov 30: other companies' scheduled tasks you can turn off, one by one.
// Which tasks are offered, the backup and the "only back on" Undo are tested
// in frameforge-core; this checks the screen, the preview and the script
// keep the same rules.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState, sampleFixes } = await import(`${dist}/js/mock.js`);
const { renderFixes, fixesThatDoSomething } = await import(`${dist}/js/views/fixes.js`);
const { fixName } = await import(`${dist}/js/compare.js`);
const { stillNeeded } = await import(`${dist}/js/actions.js`);

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const rules = core('rules.rs');
const tasksRs = core('tasks.rs');
const backupRs = core('backup.rs');
const parseRs = core('parse.rs');
const sched = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'sched.rs'), 'utf8').replace(/\r\n/g, '\n');
const fixesRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'fixes.rs'), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');

// --- 1. The fix: Optional, needs admin, nothing picked, same words ---------
{
  const f = sampleFixes.find((x) => x.id === 'sched-tasks');
  assert.ok(f, 'in the preview');
  assert.ok(rules.includes(f.why), 'same words as the app');
  assert.ok(rules.includes('format!("Choose scheduled tasks to turn off ({n} found)")'));
  assert.equal(f.risk, 'moderate');
  assert.equal(f.selected, false);
  assert.equal(f.needsAdmin, true);
  assert.equal(f.gain, 0);
  assert.ok(f.undoable && !f.infoOnly && !f.trial && !f.restart);
  assert.ok(f.tasks.length > 0 && f.tasks.every((x) => !x.selected), 'none picked for you');
  assert.ok(f.tasks.every((x) => x.id === x.folder + x.name), 'the id is the full name');
  assert.ok(f.tasks.every((x) => !x.folder.toLowerCase().startsWith('\\microsoft\\')));
  assert.equal(fixName('sched-tasks'), 'Scheduled tasks off');
  assert.ok(!/fps/i.test(f.why));
  assert.deepEqual(f.changes.map((c) => [c.setting, c.now, c.new]), [['Each task you tick', 'On', 'Off (nothing is deleted)']]);
  assert.ok(rules.includes('"Each task you tick"') && rules.includes('"Off (nothing is deleted)"'));
}

// --- 2. The screen: list only once the fix is on, every switch off ----------
{
  const s = initialState();
  const out = renderFixes(s).value;
  const opt = out.slice(out.indexOf('id="g-opt"'));
  assert.ok(opt.includes('Choose scheduled tasks to turn off (3 found)'), 'under Optional');
  assert.ok(!out.includes('Scheduled tasks to turn off"'), 'no list until the fix is on');
  const plan = out.slice(out.indexOf('id="plan-title"'));
  assert.ok(!plan.includes('Choose scheduled tasks'), 'not in the plan');

  const on = initialState();
  on.fixes.find((x) => x.id === 'sched-tasks').selected = true;
  const html = renderFixes(on).value;
  assert.ok(html.includes('aria-label="Scheduled tasks to turn off"'));
  for (const x of on.fixes.find((f) => f.id === 'sched-tasks').tasks) {
    assert.ok(html.includes(`Turn off the scheduled task ${x.name}`), `switch for ${x.name}`);
  }
  assert.ok(html.includes("Google Update. Turn off only if you&#39;ll update it yourself") || html.includes("Google Update. Turn off only if you'll update it yourself"), 'updaters say so');
  assert.ok(html.includes('Only turn off if you know what it is'));
  assert.ok(!fixesThatDoSomething(on.fixes).some((x) => x.id === 'sched-tasks'), 'on with nothing ticked does nothing');
  on.fixes.find((x) => x.id === 'sched-tasks').tasks[2].selected = true;
  assert.ok(fixesThatDoSomething(on.fixes).some((x) => x.id === 'sched-tasks'));

  // Without admin in the real app, every switch is locked off.
  on.real = true;
  on.isAdmin = false;
  const locked = renderFixes(on).value;
  assert.ok(locked.includes('Open TweakHawk as admin to change it.'));

  const esc = initialState();
  const f = esc.fixes.find((x) => x.id === 'sched-tasks');
  f.selected = true;
  f.tasks[0].name = '<img src=x>';
  f.tasks[0].program = '"><b>';
  const e = renderFixes(esc).value;
  assert.ok(!e.includes('<img src=x>') && !e.includes('"><b>'), 'task names and programs are escaped');

  // Not one of the "settled" fixes: other tasks can stay on after Apply.
  assert.deepEqual(stillNeeded([sampleFixes.find((x) => x.id === 'sched-tasks')], sampleFixes), []);
}

// --- 3. The core and Windows code keep the safety lines ---------------------
{
  assert.ok(/fn split_task_id/.test(tasksRs) && tasksRs.includes(String.raw`starts_with(r"\microsoft\")`), "Windows' own tasks are never turned off or on");
  assert.ok(/UndoStep::EnableTask/.test(backupRs) && !/DisableTask|DeleteTask/.test(backupRs), 'Undo only turns tasks back on');
  assert.ok(/fn turn_off/.test(sched) && /fn turn_on/.test(sched));
  for (const bad of ['Unregister-ScheduledTask', 'Register-ScheduledTask', 'Start-ScheduledTask', 'Stop-ScheduledTask', 'New-ScheduledTask', 'schtasks']) {
    assert.ok(!sched.includes(bad), `the app never uses ${bad}`);
    assert.ok(!ps.includes(bad), `the script never uses ${bad}`);
  }
  // The task's name reaches PowerShell only through the environment.
  assert.ok(sched.includes('$env:FF_TASK_PATH') && sched.includes('$env:FF_TASK_NAME'));
  assert.ok(!/format!\([^)]*ONE/.test(sched) && !/ONE\.replace/.test(sched), 'the script text is never built from a name');
  assert.ok(/fn fix_sched_tasks/.test(fixesRs) && fixesRs.includes('tasks::task_offer(&now)'), 'the offer is read again before any change');
  assert.ok(fixesRs.includes('backup.record_task(path, name)'), 'saved before the change');
  assert.ok(parseRs.includes('pub const PROTECTED_STARTUP'));
}

// --- 4. The script: same offer, same backup entry, same "only back on" Undo
{
  for (const fn of ['Test-TaskIdOk', 'Test-WindowsProgram', 'Get-TaskOffer', 'Find-OneTask', 'Disable-ThirdPartyTask']) {
    assert.ok(ps.includes(`function ${fn}`), fn);
  }
  // The protected words match the app's lists.
  const list = (name) => {
    const m = tasksRs.match(new RegExp(`const ${name}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`));
    return [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
  };
  const psWords = (name) => ps.match(new RegExp(`\\$script:${name} = '[^']*?\\(([^)]*)\\)'`))[1].split('|');
  assert.deepEqual(psWords('ProtectedTask'), list('PROTECTED_TASK'));
  assert.deepEqual(psWords('ProtectedTaskWord'), list('PROTECTED_TASK_WORDS'));
  assert.ok(tasksRs.includes('pub const MAX_OFFER: usize = 40;') && ps.includes('$script:MaxTaskOffer = 40'));
  assert.ok(ps.includes("Type = 'ScheduledTask'; Path = $Path; Name = $Name; Existed = $true; Kind = 'Enabled'; Value = 1"), 'the same backup entry as the app');
  assert.ok(backupRs.includes('kind_of_entry: "ScheduledTask".into()') && backupRs.includes('kind: Some("Enabled".into())') && backupRs.includes('value: Some(BackupValue::Number(1))'));
  assert.ok(ps.includes('format!("task|') === false && ps.includes('$id = "task|$Path$Name"') && backupRs.includes('format!("task|{path}{name}")'), 'the same id');
  const undo = ps.slice(ps.indexOf("elseif ($e.Type -eq 'ScheduledTask')"), ps.indexOf("else { throw 'unknown kind of entry' }"));
  assert.ok(undo.includes('Enable-ScheduledTask') && !undo.includes('Disable-ScheduledTask'), 'script Undo only turns tasks back on');
  assert.ok(undo.includes('Test-TaskIdOk'), 'and only tasks it may turn off');
  assert.ok(ps.split('Disable-ScheduledTask').length === 2, 'one place turns a task off');
  assert.ok(ps.includes("Id = 'sched-tasks'") && ps.includes('Admin = $true'));
}

console.log('sched-tasks-test: ok');
