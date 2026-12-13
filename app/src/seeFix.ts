// "See fix": which Fixes card answers which Home check. Only checks that say
// "(fix available" are linked, and only when that fix is in the list.
import type { Fix } from './types.js';

const AREA_FIX: Record<string, string> = {
  'Power plan': 'power',
  'Game Mode': 'gamemode',
  'Game Bar capture': 'dvr',
  'Refresh rate': 'refresh',
  'Startup apps': 'startup',
  'Widgets': 'widgets',
  'Tips and ads': 'tips',
  'Visual effects': 'vfx',
  'Windowed games': 'windowed',
  'Mouse': 'mouse',
  'USB power saving': 'usb-suspend',
  'USB hub power saving': 'usb-hub-power',
  'Fast Startup': 'fast-startup',
  'Hibernation': 'hibernate-off',
  'Wi-Fi power saving': 'wifi-power',
  'Screen off on battery': 'screen-off-battery',
  'Delivery Optimization': 'delivery-opt',
  'Accessibility shortcuts': 'access-hotkeys',
  'Copilot': 'copilot-off',
  'Recall': 'recall-off',
  'Restart apps': 'restart-apps',
  'Background apps': 'bgapps',
  'Store apps in background': 'store-bg-deny',
  'Browsers in background': 'browser-bg',
  'Temp files': 'temp',
};

/** The id of the Fixes card for a check, or null. */
export function fixIdForCheck(area: string, tip: string | undefined, fixes: Fix[]): string | null {
  const id = AREA_FIX[area];
  if (!id || !tip || !/\(fix available/.test(tip)) return null;
  return fixes.some((f) => f.id === id) ? id : null;
}
