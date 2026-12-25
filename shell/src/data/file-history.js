/**
 * When files were opened last, for Recents and the column "Last Opened". The computer keeps the
 * list in the home folder, see system/src/history.rs. In a browser it is kept until the page
 * closes.
 */
import { call, system } from '../core/system.js';

/** Paths with the time in milliseconds. */
let times = new Map();
let asked = null;

export const openedAt = ({ path, opened }) => (path ? times.get(path) : opened) ?? null;

/** Reads the list once, or again with `anew`. The promise says whether it was read now. */
export function loadHistory(anew = false) {
  if (asked && !anew) return asked.then(() => false);
  asked = (system ? call('files.history') : Promise.resolve([...times])).then(
    (list) => ((times = new Map(list)), true),
    () => false,
  );
  return asked;
}

/** A file was opened now. `item` is the sample itself where there are no real files. */
export function noteOpened(path, item) {
  if (item && !item.path) item.opened = Date.now();
  if (!system || !path) return;
  times.set(path, Date.now());
  call('files.opened', path).catch(() => {});
}

export const recentPaths = (most = 200) =>
  [...times]
    .sort((a, b) => b[1] - a[1])
    .slice(0, most)
    .map(([path]) => path);

export async function forgetHistory() {
  times = new Map();
  if (system) await call('files.forget');
}

/** What lies in a folder with a password is forgotten when it closes. The computer does the same. */
export function forgetOpened(top) {
  for (const path of times.keys()) if (path.startsWith(`${top}/`)) times.delete(path);
}

/** A file that was renamed or moved stays in the list. */
export function followHistory(from, to) {
  if (!times.has(from)) return;
  times.set(to, times.get(from));
  times.delete(from);
}
