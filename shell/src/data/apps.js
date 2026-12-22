import { appIcon } from '../art/icons.js';
import { findApp } from './catalog.js';
import { systemApps } from './system-apps.js';

/** One lookup for built-in and installed apps, so the shell treats them the same. */
export const appName = (id) => systemApps[id]?.name ?? findApp(id).name;

export function iconFor(id) {
  if (systemApps[id]) return appIcon(id === 'about' ? 'settings' : id, systemApps[id].colors);
  const app = findApp(id);
  return appIcon(app.glyph, [`color-mix(in srgb, ${app.color}, white 26%)`, app.color]);
}
