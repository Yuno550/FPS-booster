// Sample fps tests for the browser preview, so "Compare two tests" shows how
// it looks. The real app only shows tests it recorded.
import type { FpsRun } from './types.js';

const cool = {
  nvSamples: 60, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0,
  amdHotspotMax: null, gpuTempMax: 67, gpuUseAvg: 64,
  cpuLimitSamples: 60, cpuLimited: 0, cpuLimitMin: 100,
};
const cpuLimit = (busy: number) => ({
  kind: 'cpu' as const,
  title: 'The CPU or the game is likely the limit',
  detail: `The graphics card was busy only ${busy}% of each frame and waited the rest. Graphics settings won't help much; CPU-heavy settings (view distance, crowds) and background apps matter more.`,
  rough: false,
});
const cpuAdvice = [
  'You have one RAM stick. CPU-limited games often gain from a second matching stick (dual channel).',
  'Lower CPU-heavy game settings first: view distance, crowd and physics detail.',
];
const quiet = [
  { level: 'note' as const, text: 'The NVIDIA driver reported no heat or power slowdown during the test. The hottest reading was 67 °C.' },
  { level: 'note' as const, text: "Windows didn't hold the CPU below full speed during the test." },
];

export function sampleFpsRuns(): FpsRun[] {
  return [
    {
      id: 'sample-1', name: 'Baseline', date: '2026-11-20T19:02:00Z', game: 'cs2.exe',
      frames: 8520, seconds: 60, avgFps: 142, low1Fps: 88, low01Fps: 61,
      medianMs: 6.9, stutterSpikes: 38, spread: 0.31, gpuBusyShare: 0.66, vsyncShare: 0,
      shownFps: 141, inputLagMs: 21, fastPathShare: 1,
      diagnosis: cpuLimit(66), throttle: { ...cool }, throttleNotes: quiet,
      tags: { preset: null, driver: '32.0.15.6094', windows: '26100.7462', fixes: [] },
      advice: cpuAdvice,
      autopsy: {
        hitches: 38, linedUp: 21, samples: 60,
        findings: [
          { kind: 'cpu', title: 'OneDrive was busy', detail: "It used up to 31% of the CPU near 14 of 38 hitches. TweakHawk never closes apps: close it yourself if you don't need it while you play.", hitches: 14 },
          { kind: 'disk', title: 'steamwebhelper was reading or writing', detail: 'It read or wrote up to 64 MB/s near 9 of 38 hitches. Updates, downloads and cloud sync are common causes.', hitches: 9 },
          { kind: 'gpu', title: 'chrome used the graphics card', detail: "It used up to 18% of the graphics card near 6 of 38 hitches. Video in a browser, overlays and recording apps are common. TweakHawk never closes apps: close it yourself if you don't need it while you play.", hitches: 6 },
          { kind: 'started', title: 'GoogleUpdate started', detail: 'It started near 2 of 38 hitches. Updaters and launchers that open while you play often cause a one-off hitch.', hitches: 2 },
        ],
      },
    },
    {
      id: 'sample-2', name: 'After Most fps', date: '2026-11-20T19:20:00Z', game: 'cs2.exe',
      frames: 9060, seconds: 60, avgFps: 151, low1Fps: 97, low01Fps: 64,
      medianMs: 6.5, stutterSpikes: 21, spread: 0.27, gpuBusyShare: 0.69, vsyncShare: 0,
      shownFps: 150, inputLagMs: 19, fastPathShare: 1,
      diagnosis: cpuLimit(69), throttle: { ...cool }, throttleNotes: quiet,
      tags: { preset: 'maxfps', driver: '32.0.15.6094', windows: '26100.7462', fixes: ['gamemode', 'dvr', 'power'] },
      advice: cpuAdvice,
      autopsy: { hitches: 21, linedUp: 0, samples: 60, findings: [] },
    },
    {
      id: 'sample-3', name: 'Baseline', date: '2026-11-21T20:45:00Z', game: 'witcher3.exe',
      frames: 4320, seconds: 60, avgFps: 72, low1Fps: 55, low01Fps: 47,
      medianMs: 13.8, stutterSpikes: 4, spread: 0.12, gpuBusyShare: 0.97, vsyncShare: 0,
      diagnosis: {
        kind: 'gpu', title: 'The graphics card is likely the limit',
        detail: 'It was busy 97% of each frame. Lower graphics settings or resolution to get more fps.', rough: false,
      },
      throttle: { ...cool, nvPowerCap: 52, gpuTempMax: 74, gpuUseAvg: 99 },
      throttleNotes: [
        { level: 'note', text: "The card was at its power limit for 52 of 60 seconds. That's normal at full load: it caps the boost clock, it isn't a fault." },
        { level: 'note', text: "Windows didn't hold the CPU below full speed during the test." },
      ],
      tags: { preset: 'maxfps', driver: '32.0.15.6094', windows: '26100.7462', fixes: ['gamemode', 'dvr', 'power'] },
      advice: ['Lower the resolution or graphics settings, or turn on DLSS, FSR or XeSS in the game.'],
      autopsy: {
        hitches: 4, linedUp: 3, samples: 60,
        findings: [
          { kind: 'vramJump', title: 'Video memory use jumped', detail: 'It rose by up to 900 MB in a second near 3 of 4 hitches, which usually means the game was loading new textures or a new area.', hitches: 3 },
        ],
      },
    },
    {
      id: 'sample-4', name: 'Frame gen on', date: '2026-11-22T21:10:00Z', game: 'cyberpunk2077.exe',
      frames: 6240, seconds: 60, avgFps: 104, low1Fps: 41, low01Fps: 33,
      medianMs: 9.4, stutterSpikes: 6, spread: 0.92, gpuBusyShare: 0.98, vsyncShare: 0,
      renderedFps: 52, shownFps: 104, frameGen: 'seen', generatedShare: 0.5, shownLow1Fps: 77, shownSpikes: 3,
      inputLagMs: 58, fastPathShare: 1,
      diagnosis: {
        kind: 'gpu', title: 'The graphics card is likely the limit',
        detail: 'It was busy 98% of each frame. Lower graphics settings or resolution to get more fps.', rough: false,
      },
      throttle: { ...cool, nvPowerCap: 55, gpuTempMax: 76, gpuUseAvg: 99 },
      throttleNotes: [
        { level: 'note', text: "The card was at its power limit for 55 of 60 seconds. That's normal at full load: it caps the boost clock, it isn't a fault." },
        { level: 'note', text: "Windows didn't hold the CPU below full speed during the test." },
      ],
      tags: { preset: 'quality', driver: '32.0.15.6094', windows: '26100.7462', fixes: ['gamemode', 'dvr', 'power'] },
      advice: [
        'Lower the resolution or graphics settings, or turn on DLSS, FSR or XeSS in the game.',
        'Frame generation was on, but the game made only 52 fps itself. It works best from about 60 real fps; below that it adds input lag you can feel. Lower settings until the game makes 60 or more, or turn frame generation off.',
      ],
      autopsy: { hitches: 6, linedUp: 0, samples: 60, findings: [] },
    },
  ];
}
