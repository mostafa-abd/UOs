/**
 * The names and icons that the user gave to apps and disks: id → { name, look }. The app itself is
 * not changed, so the first name and icon can always come back. See looks.js for what a look is.
 */
import { prefs, setPref } from '../core/prefs.js';

const LONGEST = 60;
/**
 * Names of apps go into the page in many places. These signs mean something to a page, so the
 * ones that look the same are used.
 */
const doubles = { '&': '＆', '<': '‹', '>': '›', '"': '”', "'": '’' };
export const plainText = (text) =>
  String(text)
    .replace(/[&<>"']/g, (sign) => doubles[sign])
    .replace(/[\p{Cc}\p{Zl}\p{Zp}]+/gu, ' ')
    .trim()
    .slice(0, LONGEST);

/** Changes the name, the look or both. An empty one brings the first one back. */
function change(pref, id, news) {
  const { [id]: before = {}, ...others } = prefs[pref] ?? {};
  const next = { ...before, ...news };
  if ('name' in news) next.name = plainText(news.name);
  for (const key of ['name', 'look']) if (!next[key]) delete next[key];
  setPref(pref, Object.keys(next).length ? { ...others, [id]: next } : others);
}

const read = (pref, id, key) =>
  Object.hasOwn(prefs[pref] ?? {}, id) ? (prefs[pref][id][key] ?? '') : '';

export const ownName = (id) => read('appLooks', id, 'name');
export const ownLook = (id) => read('appLooks', id, 'look');
export const setAppLook = (id, news) => change('appLooks', id, news);

/** The disk of the system is 'system', and the others have the number of their format. */
export const SYSTEM_DISK = 'system';
export const diskName = (id) => read('diskLooks', id, 'name');
export const diskLook = (id) => read('diskLooks', id, 'look');
export const setDiskLook = (id, news) => change('diskLooks', id, news);
