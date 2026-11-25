// SAMPLE driver panel for the preview page: what the real panel
// (core/src/driver_panel.rs) shows for an NVIDIA or AMD card on a screen
// with the given top refresh rate, with the driver still at its defaults.
// Keep the choices in step with driver_panel.rs.
import type { DriverPanel, PanelRow } from './types.js';

type Row = Omit<PanelRow, 'changed' | 'supported' | 'presetManaged' | 'now' | 'nowText'> & { now?: string; nowText?: string; presetManaged?: boolean };

function finish(rows: Row[]): PanelRow[] {
  return rows.map((r) => {
    const now = r.now;
    const label = r.choices.find((c) => c.id === now)?.label;
    return {
      ...r,
      now,
      nowText: r.nowText ?? (label ? `${label} (driver default)` : 'Driver default'),
      changed: false,
      supported: true,
      presetManaged: r.presetManaged ?? true,
    };
  });
}

function nvidia(hz: number): PanelRow[] {
  const cap = hz >= 30 ? hz - 3 : 0;
  return finish([
    { key: 'nv-power', label: 'Power management mode', source: 'NVIDIA Control Panel help', suggested: 'max', now: 'normal',
      why: "Prefer maximum performance keeps the GPU's clocks up between frames, so fps doesn't dip when a scene gets busy. It uses more power, even on the desktop.",
      choices: [{ id: 'normal', label: 'Normal' }, { id: 'max', label: 'Prefer maximum performance' }] },
    { key: 'nv-latency', label: 'Low Latency Mode', source: 'NVIDIA system latency guide', suggested: 'on', now: 'off',
      why: 'On keeps at most one frame waiting for the GPU, which cuts input lag when the GPU is the limit. Games with Reflex replace it, so it does no harm there.',
      choices: [{ id: 'off', label: 'Off' }, { id: 'on', label: 'On' }] },
    { key: 'nv-cap', label: 'Max Frame Rate', source: 'Blur Busters G-SYNC 101', suggested: cap ? 'cap' : 'off', now: 'off',
      why: cap
        ? `A cap at ${cap} fps, 3 under your screen's top rate, keeps G-SYNC on and stops frames piling up, which is lower lag than running into V-Sync. Off gives every frame the GPU can make.`
        : "FrameForge couldn't read your screen's refresh rate, so it doesn't suggest a cap.",
      choices: cap ? [{ id: 'off', label: 'Off' }, { id: 'cap', label: `${cap} fps` }] : [{ id: 'off', label: 'Off' }] },
    { key: 'nv-vsync', label: 'Vertical sync', source: 'Blur Busters G-SYNC 101', suggested: 'app', now: 'app',
      why: 'Use the 3D application setting lets each game decide. Off is the fastest but can tear. On stops tearing and, with G-SYNC and a frame cap, adds very little lag.',
      choices: [{ id: 'app', label: 'Use the 3D application setting' }, { id: 'off', label: 'Off' }, { id: 'on', label: 'On' }] },
    { key: 'nv-texture', label: 'Texture filtering quality', source: 'NVIDIA Control Panel help', suggested: 'quality', now: 'quality',
      why: 'High performance is the fastest way to filter textures. The fps gain is small, and so is the change in how it looks.',
      choices: [{ id: 'perf', label: 'High performance' }, { id: 'quality', label: 'Quality' }, { id: 'high', label: 'High quality' }] },
    { key: 'nv-refresh', label: 'Preferred refresh rate', source: 'NVIDIA Control Panel help', suggested: 'highest', now: 'app',
      why: "Highest available makes games run at your screen's top refresh rate instead of the one the game asks for, which is often 60 Hz.",
      choices: [{ id: 'app', label: 'Application-controlled' }, { id: 'highest', label: 'Highest available' }] },
    { key: 'nv-shader', label: 'Shader Cache Size', source: 'NVIDIA Control Panel help', suggested: '100gb', presetManaged: false,
      why: "Games keep the shaders they build here, so they don't build them again mid-match. A bigger cache means fewer stutters after a game or driver update. It only uses disk space as games fill it.",
      choices: [{ id: '100gb', label: '100 GB' }, { id: 'unlimited', label: 'Unlimited' }] },
    { key: 'nv-threaded', label: 'Threaded optimization', source: 'NVIDIA Control Panel help', suggested: 'auto', now: 'auto', presetManaged: false,
      why: "Spreads the driver's work over more CPU cores in OpenGL games. Auto is right for nearly every game. Turn it off only for one game that stutters with it.",
      choices: [{ id: 'auto', label: 'Auto' }, { id: 'on', label: 'On' }, { id: 'off', label: 'Off' }] },
  ]);
}

function amd(hz: number): PanelRow[] {
  const cap = hz >= 30 ? hz - 3 : 0;
  const onOff = [{ id: 'off', label: 'Off' }, { id: 'on', label: 'On' }];
  // AMD always holds a value, so nothing reads as "driver default".
  const plain = (r: Row): Row => ({ ...r, nowText: r.choices.find((c) => c.id === r.now)?.label ?? 'Something else' });
  return finish([
    plain({ key: 'amd-chill', label: 'Radeon Chill', source: 'AMD Software: Adrenalin help', suggested: 'off', now: 'off', choices: onOff,
      why: "Chill lowers fps while you stand still to save power. While it's on, AMD keeps Anti-Lag and Boost off." }),
    plain({ key: 'amd-antilag', label: 'Radeon Anti-Lag', source: 'AMD Anti-Lag pages', suggested: 'on', now: 'off', choices: onOff,
      why: 'Stops the CPU from running ahead of the GPU, which cuts input lag when the GPU is busy.' }),
    plain({ key: 'amd-boost', label: 'Radeon Boost', source: 'AMD Software: Adrenalin help', suggested: 'off', now: 'off', choices: onOff,
      why: 'Lowers the resolution only while you move fast, for more fps in the games that support it. The picture gets softer while it works.' }),
    plain({ key: 'amd-cap', label: 'Frame Rate Target Control', source: 'Blur Busters G-SYNC 101', suggested: cap ? 'cap' : 'off', now: 'off',
      choices: cap ? [{ id: 'off', label: 'Off' }, { id: 'cap', label: `${cap} fps` }] : [{ id: 'off', label: 'Off' }],
      why: cap
        ? `A cap at ${cap} fps, 3 under your screen's top rate, keeps FreeSync on and the GPU cooler. Off gives every frame the GPU can make.`
        : "FrameForge couldn't read your screen's refresh rate, so it doesn't suggest a cap." }),
    plain({ key: 'amd-vsync', label: 'Wait for Vertical Refresh', source: 'AMD Software: Adrenalin help', suggested: 'offapp', now: 'offapp',
      why: 'Off, unless the game asks lets each game decide and defaults to the fastest. Always on stops tearing but adds lag.',
      choices: [{ id: 'offapp', label: 'Off, unless the game asks' }, { id: 'off', label: 'Always off' }, { id: 'onapp', label: 'On, unless the game says no' }, { id: 'on', label: 'Always on' }] }),
    plain({ key: 'amd-enhancedsync', label: 'Radeon Enhanced Sync', source: 'AMD Software: Adrenalin help', suggested: 'off', now: 'off', choices: onOff, presetManaged: false,
      why: 'Cuts tearing with less lag than V-Sync when fps runs above your refresh rate, but it can stutter in some games. Leave it off unless you see tearing.' }),
    plain({ key: 'amd-sharpening', label: 'Radeon Image Sharpening', source: 'AMD Software: Adrenalin help', suggested: 'off', now: 'off', choices: onOff,
      why: 'Makes a softer picture look crisper for almost no fps. Handy when a game upscales or Boost is on.' }),
  ]);
}

/** The sample panel for a sample PC's graphics card. */
export function sampleDriverPanel(vendor: string, hz: number): DriverPanel {
  if (vendor === 'nvidia') return { app: 'NVIDIA Control Panel', rows: nvidia(hz) };
  if (vendor === 'amd') return { app: 'AMD Software', rows: amd(hz) };
  return { app: '', rows: [], problem: 'FrameForge can only show NVIDIA and AMD driver settings, and this PC has neither.' };
}
