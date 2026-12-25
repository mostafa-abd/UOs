import { appIcon, imageIcon, letterIcon, ownIcon } from '../art/icons.js';
import { ownName } from './app-looks.js';
import { colorOf, pictureFailed, pictureOf } from './app-pictures.js';
import { findApp, findSample } from './catalog.js';
import { ANDROID, ANDROID_WINDOW, WINDOWS_WINDOW, WINE } from './live-apps.js';
import { systemApps } from './system-apps.js';

/** One lookup for built-in and installed apps, so the shell treats them the same. */
export const firstName = (id) => systemApps[id]?.name ?? findApp(id)?.name ?? 'App';
/** The name that the user gave it, or its own. */
export const appName = (id) => ownName(id) || firstName(id);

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
export function iconFor(id) {
  const own = systemApps[id];
  const app = own ?? findApp(id);
  const picture = app && pictureOf({ id, ...app });
  if (picture) return imageIcon(picture.url, picture.full, id);
  if (own) return ownIcon(id, own.colors);
  if (signs[id]) return appIcon(signs[id]);
  if (!app) return appIcon('apps', unknown);
  const sample = findSample(id);
  return sample ? appIcon(sample.glyph, sample.color) : letterIcon(app.name, colorOf(app.name));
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
