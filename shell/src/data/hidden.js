/**
 * Folders and apps that the user does not want to see. Hiding only tidies up. The mark of a folder
 * is on the folder itself, see system/src/vault/hide.rs, and hidden apps are a setting.
 */
import { isFresh } from '../core/fresh.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';

/** They are the way to everything else, and to the list that shows an app again. */
const SEEN = ['files', 'settings', 'apps', 'setup', 'info'];
export const canHideApp = (id) => Boolean(id) && !SEEN.includes(id);
export const isAppHidden = (id) => prefs.hiddenApps.includes(id);
export const hideApp = (id) =>
  canHideApp(id) && setPref('hiddenApps', [...new Set([...prefs.hiddenApps, id])]);
export const showApp = (id) =>
  setPref(
    'hiddenApps',
    prefs.hiddenApps.filter((other) => other !== id),
  );

/** { path, name } of each hidden folder, or null until the computer has looked for them. */
let folders = null;
let asked = 0;
export const hiddenFolders = () => folders ?? [];

/** Looks for hidden folders. Answers whether the list is another one now. */
export async function findHidden(isNews = false) {
  // Drawing a window again does not have to search the whole disk again.
  if (!system || (!isNews && isFresh(asked, 10_000))) return false;
  asked = Date.now();
  const found = await call('vault.hidden').catch(() => folders ?? []);
  const isSame = JSON.stringify(found) === JSON.stringify(folders ?? []);
  folders = found;
  return !isSame;
}
