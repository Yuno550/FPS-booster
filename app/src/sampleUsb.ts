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

/** Before Refresh: the keyboard goes through the monitor's hub. */
export function sampleUsb(moved = false): UsbReport {
  const keyboard: UsbReport['devices'][number] = moved
    ? {
      id: 'USB\\VID_1532&PID_0084\\0002',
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
      id: 'USB\\VID_1532&PID_0084\\0002',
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
  return { devices: [mouse, keyboard], controllers: controllers() };
}
