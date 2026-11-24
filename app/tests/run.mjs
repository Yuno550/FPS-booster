// Runs the UI tests against the built screens in dist/ (npm run build first).
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
const dist = resolve('dist');
for (const file of ['profiles-test.mjs', 'views-test.mjs', 'profiles-sim.mjs', 'actions-sim.mjs']) {
  execFileSync(process.execPath, [resolve('tests', file), dist], { stdio: 'inherit' });
}
