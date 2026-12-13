// Runs the UI tests against the built screens in dist/ (npm run build first).
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
// A file:// address, so import() works with Windows paths like D:\a\...
const dist = pathToFileURL(resolve('dist')).href;
for (const file of ['store-test.mjs', 'profiles-test.mjs', 'views-test.mjs', 'hardware-test.mjs', 'profiles-sim.mjs', 'actions-sim.mjs', 'phase2-test.mjs', 'phase3-test.mjs', 'phase4-test.mjs', 'prerelease-test.mjs', 'noise-test.mjs', 'noise-sim.mjs', 'phase-a-test.mjs', 'phase-a-sim.mjs', 'phase-b-test.mjs', 'phase-b-sim.mjs', 'phase-c-test.mjs', 'phase-c-sim.mjs', 'bughunt-nov26-test.mjs', 'audit-nov26-test.mjs', 'easier-home-test.mjs', 'research-top5-test.mjs', 'fast-startup-test.mjs', 'delivery-optimization-test.mjs', 'access-ai-toggles-test.mjs', 'sched-tasks-test.mjs', 'cleanup-card-test.mjs', 'trust-and-optimizers-test.mjs', 'result-chips-search-test.mjs', 'stability-firmware-test.mjs', 'apply-safety-test.mjs', 'trust-history-test.mjs', 'storage-hibernation-test.mjs', 'latency-power-test.mjs', 'small-checks-test.mjs', 'rename-test.mjs', 'launch-polish-test.mjs', 'onedrive-tip-test.mjs', 'updates-test.mjs', 'overlay-stack-test.mjs', 'guide-test.mjs', 'bughunt-dec10-test.mjs', 'bughunt-dec11-test.mjs', 'ram-bloat-pack-test.mjs', 'usb-hub-power-test.mjs', 'shader-stutter-test.mjs', 'bughunt-dec11b-test.mjs', 'honest-fps-test.mjs', 'four-ideas-test.mjs', 'redtail-test.mjs', 'motion-test.mjs', 'background-apps-test.mjs', 'storage-vitals-test.mjs', 'game-strip-test.mjs', 'design-polish-test.mjs', 'look-page-test.mjs', 'i18n-test.mjs']) {
  execFileSync(process.execPath, [resolve('tests', file), dist], { stdio: 'inherit' });
}
