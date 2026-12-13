// Made-up drive, processes, SSDs and old installers for the preview page.
// The real app reads these from Windows (only reads).
import type { SampleNode } from './treemap.js';
import type { DriveSpace, OldInstaller, ProcessRow, SsdHealth, Vitals } from './types.js';

const GB = 1024 ** 3;
const MB = 1024 ** 2;

const file = (name: string, gb: number, category: SampleNode['category']): SampleNode => ({ name, bytes: Math.round(gb * GB), category });
const folder = (name: string, category: SampleNode['category'], children: SampleNode[]): SampleNode => ({
  name,
  bytes: children.reduce((a, c) => a + c.bytes, 0),
  category,
  children,
});

/** What Look closer finds in the sample's one folder past the scan's depth. */
export const SAMPLE_CLOSER: SampleNode[] = [
  file('Ghost of Tsushima.mp4', 6.2, 'media'),
  file('Clips 2026-11.zip', 3.1, 'media'),
  file('Highlights.mkv', 2.4, 'media'),
  file('thumbnails.db', 0.2, 'media'),
];

/** The sample C: drive. Sizes add up, like a real scan. */
export function sampleDrive(): SampleNode {
  const steam = folder('steamapps', 'games', [
    folder('common', 'games', [
      folder('Cyberpunk 2077', 'games', [file('archive', 61.5, 'games'), file('bin', 2.6, 'games'), file('engine', 1.1, 'games')]),
      folder('Baldurs Gate 3', 'games', [file('Data', 118.2, 'games'), file('bin', 1.9, 'games')]),
      folder('Counter-Strike Global Offensive', 'games', [file('game', 33.4, 'games')]),
      folder('Apex Legends', 'games', [file('vpk', 72.8, 'games'), file('paks', 4.1, 'games')]),
      folder('Elden Ring', 'games', [file('Game', 48.7, 'games')]),
    ]),
    folder('shadercache', 'caches', [file('1091500', 2.2, 'caches'), file('1086940', 1.4, 'caches'), file('730', 0.6, 'caches')]),
    folder('downloading', 'games', [file('state_1245620.patch', 3.8, 'games')]),
  ]);
  const users = folder('Users', 'system', [
    folder('Player', 'system', [
      folder('Downloads', 'media', [
        file('Win11_24H2_English_x64.iso', 5.8, 'media'),
        file('GeForce_Experience_v3.27.exe', 0.15, 'media'),
        file('SteamSetup.exe', 0.002, 'media'),
        file('Recording 2026-10-02.mp4', 4.4, 'media'),
      ]),
      folder('Videos', 'media', [{ name: 'Captures', bytes: Math.round(11.9 * GB), category: 'media', unread: true }]),
      folder('AppData', 'caches', [
        folder('Local', 'caches', [
          folder('Temp', 'caches', [file('chrome_installer.log', 0.01, 'caches'), file('nvidia', 1.6, 'caches'), file('other', 2.9, 'caches')]),
          folder('NVIDIA', 'caches', [file('DXCache', 3.3, 'caches'), file('GLCache', 0.9, 'caches')]),
          folder('Google', 'caches', [file('Chrome User Data', 4.7, 'caches')]),
          folder('Discord', 'caches', [file('Cache', 1.2, 'caches'), file('app-1.0.9170', 0.4, 'caches')]),
        ]),
        folder('Roaming', 'caches', [file('Spotify', 3.4, 'caches'), file('Code', 0.8, 'caches')]),
      ]),
      folder('Documents', 'system', [file('My Games', 2.1, 'games'), file('School', 1.3, 'system')]),
      folder('Pictures', 'media', [file('Screenshots', 2.6, 'media')]),
    ]),
  ]);
  const windows = folder('Windows', 'system', [
    file('WinSxS', 9.8, 'system'),
    file('System32', 6.4, 'system'),
    file('Installer', 4.2, 'system'),
    file('SoftwareDistribution', 2.7, 'caches'),
    file('Temp', 0.9, 'caches'),
    file('Other Windows files', 3.6, 'system'),
  ]);
  return folder('C:', 'system', [
    folder('Program Files (x86)', 'system', [folder('Steam', 'games', [steam, file('Steam app', 1.4, 'system')]), file('Other apps', 6.3, 'system')]),
    users,
    windows,
    folder('Program Files', 'system', [file('NVIDIA Corporation', 2.4, 'system'), file('Microsoft Office', 3.9, 'system'), file('Other apps', 8.2, 'system')]),
    folder('XboxGames', 'games', [folder('Forza Horizon 5', 'games', [file('Content', 128.5, 'games')])]),
    file('pagefile.sys', 16, 'system'),
    file('hiberfil.sys', 12.6, 'system'),
    folder('ProgramData', 'system', [file('Package Cache', 3.1, 'caches'), file('Microsoft', 2.2, 'system'), file('Other', 1.4, 'system')]),
  ]);
}

/** Two fixed drives: C: with Windows and games, D: with a second library. */
export function sampleDrives(): DriveSpace[] {
  return [
    { drive: 'C:', freeBytes: Math.round(212 * GB), sizeBytes: Math.round(931 * GB), system: true, games: true },
    { drive: 'D:', freeBytes: Math.round(388 * GB), sizeBytes: Math.round(1863 * GB), system: false, games: true },
  ];
}

/** One NVMe drive that looks fine and one SATA drive that's warm. */
export function sampleSsd(): SsdHealth[] {
  return [
    { name: 'Samsung SSD 980 PRO 1TB', drives: ['C:'], temperature: 44, wearUsed: 7, lifeLeft: 93, mediaErrors: 0, status: 'good', problems: [] },
    { name: 'Crucial MX500 2TB', drives: ['D:'], temperature: 71, wearUsed: 31, lifeLeft: 69, mediaErrors: 0, status: 'warn', problems: ['It is running warm: 71°C (warns at 70°C)'] },
  ];
}

/** Network that wobbles a bit, like a download in the background. */
export function sampleVitals(tick: number): Vitals {
  const wave = (a: number, b: number) => Math.max(0, a + Math.sin(tick / b) * a * 0.6 + ((tick * 7919) % 13) * a * 0.02);
  return { netUp: wave(0.18 * MB, 5), netDown: wave(2.4 * MB, 7), cores: 16, drives: sampleDrives() };
}

const PROCS: Omit<ProcessRow, 'cpu'>[] = [
  { name: 'chrome', count: 23, ramMb: 2840, tag: 'background' },
  { name: 'Discord', count: 6, ramMb: 712, tag: 'overlay' },
  { name: 'explorer', count: 1, ramMb: 186, tag: 'windows' },
  { name: 'Spotify', count: 5, ramMb: 431, tag: 'background' },
  { name: 'steamwebhelper', count: 8, ramMb: 604, tag: 'background' },
  { name: 'MsMpEng', count: 1, ramMb: 233, tag: 'windows' },
  { name: 'Widgets', count: 1, ramMb: 118, tag: 'preinstalled' },
  { name: 'NVIDIA Overlay', count: 2, ramMb: 152, tag: 'overlay' },
  { name: 'Code', count: 11, ramMb: 1290, tag: null },
  { name: 'dwm', count: 1, ramMb: 140, tag: 'windows' },
  { name: 'OneDrive', count: 1, ramMb: 96, tag: 'background' },
  { name: 'PhoneExperienceHost', count: 1, ramMb: 88, tag: 'preinstalled' },
  { name: 'iCUE', count: 3, ramMb: 341, tag: 'background' },
  { name: 'TweakHawk', count: 2, ramMb: 74, tag: null },
  { name: 'svchost', count: 84, ramMb: 980, tag: 'windows' },
];

/** The sample's busiest programs, sorted like the real table. */
export function sampleProcesses(tick: number, sort: 'ram' | 'cpu' | 'name'): ProcessRow[] {
  const rows = PROCS.map((p, i) => ({ ...p, cpu: Math.round(Math.abs(Math.sin((tick + i * 3) / 4)) * (p.count > 5 ? 6 : 2) * 10) / 10 }));
  if (sort === 'name') return rows.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
  if (sort === 'cpu') return rows.sort((a, b) => b.cpu - a.cpu || b.ramMb - a.ramMb);
  return rows.sort((a, b) => b.ramMb - a.ramMb);
}

/** Old installers the sample's Downloads folder holds. */
export function sampleInstallers(): OldInstaller[] {
  const now = Math.floor(Date.now() / 1000);
  const old = (name: string, mb: number, days: number): OldInstaller => ({ name, bytes: Math.round(mb * MB), ageDays: days, modifiedSecs: now - days * 86400 });
  return [
    old('Win11_24H2_English_x64.iso', 5939, 61),
    old('GeForce_Experience_v3.27.exe', 152, 33),
    old('vc_redist.x64.msi', 25, 19),
    old('SteamSetup.exe', 2.3, 140),
  ];
}
