// The OneDrive tip, shown where TweakHawk names OneDrive (Background noise on
// Home, the startup apps list on Fixes). Read only: the button opens Windows
// Settings > Apps > Installed apps, and uninstalling stays your own step.
import { t } from '../i18n/index.js';
import { html, SafeHtml } from '../ui.js';

export function oneDriveTip(where: 'home' | 'fixes'): SafeHtml {
  return html`
    <p class="row-note">${t('tip.oneDrive')}</p>
    <button class="btn btn-small" data-action="openInstalledApps" data-key="onedrive-apps-${where}">${t('tip.openInstalledApps')}</button>`;
}
