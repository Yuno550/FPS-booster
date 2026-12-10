// Sample USB ports for the browser preview, written the way the Rust side
// (core/src/usb.rs) would describe a typical gaming PC. Refresh in the
// preview swaps to the second one, as if the keyboard had been moved.
import type { UsbReport } from './types.js';

const controllers = (): UsbReport['controllers'] => [
  {
    label: 'Controller 1',
    name: 'Intel(R) USB 3.20 eXtensible Host Controller',
    maker: 'Intel',
    main: true,
    devices: ['G502 HERO Gaming Mouse', 'Razer Huntsman'],
    busy: [],
  },
  {
    label: 'Controller 2',
    name: 'ASMedia USB 3.20 eXtensible Host Controller',
    maker: 'ASMedia (extra chip)',
    main: false,
    devices: ['Logitech BRIO'],
    busy: ['Logitech BRIO (webcam)'],
  },
];

const mouse: UsbReport['devices'][number] = {
  id: 'USB\\VID_046D&PID_C08B\\0001',
  model: 'usb\\vid_046d&pid_c08b',
  place: 'USB\\ROOT_HUB30\\4&1|PCI\\VEN_8086&DEV_7AE0\\3&A0#3',
  name: 'G502 HERO Gaming Mouse',
  mouse: true,
  keyboard: true,
  wireless: false,
  controller: 'Controller 1',
  port: 3,
  hubs: [],
  speed: 'full',
  pollHz: 1000,
  verdict: 'best',
  reasons: [
    "It's plugged straight into the PC, with no hub in between.",
    'That port is run by your Intel controller.',
    'It runs at USB 1.1 speed, which is normal for a mouse.',
    'It asks to be read 1000 times a second (1000 Hz).',
  ],
  tip: null,
};

const HUB_SOURCE = "Read from Device Manager's Power Management setting for each hub (root\\wmi MSPower_DeviceEnable)";

/** Each hub the mouse and keyboard are on, with its power box. Before the
 *  move the keyboard also goes through the monitor's hub. */
function hubPower(moved: boolean, keyboardId: string): NonNullable<UsbReport['hubPower']> {
  const root = {
    id: 'USB\\ROOT_HUB30\\4&1',
    name: 'USB Root Hub (USB 3.0) on Controller 1',
    controller: 'Controller 1',
    root: true,
    holds: ['G502 HERO Gaming Mouse', 'Razer Huntsman'],
    deviceIds: [mouse.id, keyboardId],
    instance: 'USB\\ROOT_HUB30\\4&1_0',
    state: { kind: 'on' as const },
    source: HUB_SOURCE,
  };
  if (moved) return [root];
  return [
    root,
    {
      id: 'USB\\VID_05E3&PID_0610\\5&HUB',
      name: 'USB2.1 Hub on Controller 1',
      controller: 'Controller 1',
      root: false,
      holds: ['Razer Huntsman'],
      deviceIds: [keyboardId],
      instance: 'USB\\VID_05E3&PID_0610\\5&HUB_0',
      state: { kind: 'on' as const },
      source: HUB_SOURCE,
    },
  ];
}

/** Before Refresh: the keyboard goes through the monitor's hub. */
export function sampleUsb(moved = false): UsbReport {
  const keyboard: UsbReport['devices'][number] = moved
    ? {
      // No serial number, so Windows gives it a new id in a new port.
      id: 'USB\\VID_1532&PID_0084\\5&2B7C&0&5',
      model: 'usb\\vid_1532&pid_0084',
      place: 'USB\\ROOT_HUB30\\4&1|PCI\\VEN_8086&DEV_7AE0\\3&A0#5',
      name: 'Razer Huntsman',
      mouse: false,
      keyboard: true,
      wireless: false,
      controller: 'Controller 1',
      port: 5,
      hubs: [],
      speed: 'full',
      pollHz: 1000,
      verdict: 'best',
      reasons: [
        "It's plugged straight into the PC, with no hub in between.",
        'That port is run by your Intel controller.',
        'It runs at USB 1.1 speed, which is normal for a keyboard.',
        'It asks to be read 1000 times a second (1000 Hz).',
      ],
      tip: null,
    }
    : {
      id: 'USB\\VID_1532&PID_0084\\6&1A9E&0&1',
      model: 'usb\\vid_1532&pid_0084',
      place: 'USB\\VID_05E3&PID_0610\\5&HUB|USB\\ROOT_HUB30\\4&1|PCI\\VEN_8086&DEV_7AE0\\3&A0#1',
      name: 'Razer Huntsman',
      mouse: false,
      keyboard: true,
      wireless: false,
      controller: 'Controller 1',
      port: 1,
      hubs: ['USB2.1 Hub'],
      speed: 'full',
      pollHz: 1000,
      verdict: 'move',
      reasons: [
        'It goes through a hub (USB2.1 Hub), which adds a step and shares its bandwidth.',
        'That port is run by your Intel controller.',
        'It runs at USB 1.1 speed, which is normal for a keyboard.',
        'It asks to be read 1000 times a second (1000 Hz).',
      ],
      tip: 'Plug your keyboard straight into a port on the back of the PC, then press Refresh.',
    };
  return { devices: [mouse, keyboard], controllers: controllers(), hubPower: hubPower(moved, keyboard.id) };
}
