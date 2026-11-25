// Sample fps tests for the browser preview, so "Compare two tests" shows how
// it looks. The real app only shows tests it recorded.
import type { FpsRun } from './types.js';

const cool = {
  nvSamples: 60, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0,
  amdHotspotMax: null, gpuTempMax: 67, gpuUseAvg: 64,
};
const cpuLimit = (busy: number) => ({
  kind: 'cpu' as const,
  title: 'The CPU or the game is likely the limit',
  detail: `The graphics card was busy only ${busy}% of each frame and waited the rest. Graphics settings won't help much; CPU-heavy settings (view distance, crowds) and background apps matter more.`,
  rough: false,
});
const quiet = [{ level: 'note' as const, text: 'The NVIDIA driver reported no heat or power slowdown during the test. The hottest reading was 67 °C.' }];

export function sampleFpsRuns(): FpsRun[] {
  return [
    {
      id: 'sample-1', name: 'Baseline', date: '2026-11-20T19:02:00Z', game: 'cs2.exe',
      frames: 8520, seconds: 60, avgFps: 142, low1Fps: 88, low01Fps: 61,
      medianMs: 6.9, stutterSpikes: 38, spread: 0.31, gpuBusyShare: 0.66, vsyncShare: 0,
      diagnosis: cpuLimit(66), throttle: { ...cool }, throttleNotes: quiet,
      tags: { preset: null, driver: '32.0.15.6094', fixes: [] },
    },
    {
      id: 'sample-2', name: 'After Max FPS', date: '2026-11-20T19:20:00Z', game: 'cs2.exe',
      frames: 9060, seconds: 60, avgFps: 151, low1Fps: 97, low01Fps: 64,
      medianMs: 6.5, stutterSpikes: 21, spread: 0.27, gpuBusyShare: 0.69, vsyncShare: 0,
      diagnosis: cpuLimit(69), throttle: { ...cool }, throttleNotes: quiet,
      tags: { preset: 'maxfps', driver: '32.0.15.6094', fixes: ['gamemode', 'dvr', 'power'] },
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
      throttleNotes: [{ level: 'note', text: "The card was at its power limit for 52 of 60 seconds. That's normal at full load: it caps the boost clock, it isn't a fault." }],
      tags: { preset: 'maxfps', driver: '32.0.15.6094', fixes: ['gamemode', 'dvr', 'power'] },
    },
  ];
}
