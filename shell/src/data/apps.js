import { appIcon, imageIcon } from '../art/icons.js';
import { findApp } from './catalog.js';
import { systemApps } from './system-apps.js';

/** One lookup for built-in and installed apps, so the shell treats them the same. */
export const appName = (id) => systemApps[id]?.name ?? findApp(id)?.name ?? 'App';

/** The name as it is, for a file. Names from the stores are safe for markup, so ' is &#39; there. */
export const plainName = (id) =>
  appName(id).replace(/&#(\d+);/g, (_, code) => String.fromCharCode(code));

/** For a window of a program that nobody knows. */
const unknown = { glyph: 'apps', color: '#5b6472' };

export function iconFor(id) {
  if (systemApps[id]) return appIcon(id === 'about' ? 'settings' : id, systemApps[id].colors);
  const app = findApp(id) ?? unknown;
  if (app.image) return imageIcon(app.image, app.store === 'linux');
  return appIcon(app.glyph, [`color-mix(in srgb, ${app.color}, white 26%)`, app.color]);
}
