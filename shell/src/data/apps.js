import { esc } from '../core/dom.js';
import { appIcon, imageIcon, letterIcon, ownIcon } from '../art/icons.js';
import { appLook } from '../art/look-icons.js';
import { ownLook, ownName } from './app-looks.js';
import { colorOf, pictureFailed, pictureOf } from './app-pictures.js';
import { automationOf } from './automation-apps.js';
import { findApp, findSample } from './catalog.js';
import { isOurName } from './automations.js';
import { ANDROID, ANDROID_WINDOW, WINDOWS_WINDOW, WINE } from './live-apps.js';
import { drawable, readLook } from './looks.js';
import { appOf, systemApps } from './system-apps.js';

/** One lookup for built-in and installed apps, so the shell treats them the same. */
export const firstName = (id) =>
  systemApps[id]?.name ?? automationName(id) ?? findApp(id)?.name ?? 'App';
/** Its name comes from a person, so it is made safe like the names from the stores. */
const automationName = (id) => {
  const automation = automationOf(id);
  return automation && (isOurName(automation.name) ? automation.name : esc(automation.name));
};
/** The name that the user gave it, or its own. Every window of an app has the name of the app. */
export const appName = (id) => ownName(appOf(id)) || firstName(appOf(id));

/** What has no picture because it is no app of its own, and a window that nobody knows. */
const signs = {
  [WINE]: 'store-windows',
  [WINDOWS_WINDOW]: 'store-windows',
  [ANDROID]: 'store-android',
  [ANDROID_WINDOW]: 'store-android',
};
const unknown = ['#8b93a1', '#5b6472'];
/** The name as it is, for a file. Names from the stores are safe for markup, so ' is &#39; there. */
export const plainName = (id) =>
  appName(id).replace(/&#(\d+);/g, (_, code) => String.fromCharCode(code));

/** Its own picture first, then a drawing, and at last its first letter. Never the sign of a kind. */
export function iconFor(window) {
  const id = appOf(window);
  const automation = automationOf(id);
  if (automation) {
    const { look: sign, color } = automation;
    return appLook(drawable({ color, symbol: sign }), () => appIcon('automations'));
  }
  const look = readLook(ownLook(id));
  return look ? appLook(drawable(look), (color) => firstIcon(id, color)) : firstIcon(id);
}

/** The icon that an app brings along, on a tile of another color if there is one. */
export function firstIcon(id, color) {
  const own = systemApps[id];
  const app = own ?? findApp(id);
  const picture = app && pictureOf({ id, ...app });
  if (picture) return imageIcon(picture.url, color ? false : picture.full, id, color);
  if (own) return color ? appIcon(id, color, true) : ownIcon(id, own.colors);
  if (signs[id]) return appIcon(signs[id], color, Boolean(color));
  if (!app) return appIcon('apps', unknown);
  const sample = findSample(id);
  return sample
    ? appIcon(sample.glyph, color ?? sample.color, Boolean(color))
    : letterIcon(app.name, color ?? colorOf(app.name));
}

/** An address can be gone, or there is no network. Then the icon is drawn without the picture. */
globalThis.document?.addEventListener?.(
  'error',
  ({ target }) => {
    const icon = target.closest?.('svg[data-app]');
    if (!icon || !target.matches('.app-picture')) return;
    pictureFailed(target.getAttribute('href'));
    icon.outerHTML = iconFor(icon.dataset.app);
  },
  true,
);
