/** Which folders the sidebar of Files shows, and in which order. */
import { prefs, setPref } from '../core/prefs.js';
import { listDisks, diskAt, diskPath } from './disks.js';
import { folders, placeAt } from './folders.js';
import { vaultAround } from './vaults.js';

export const firstFavourites = [
  'applications',
  'desktop',
  'documents',
  'downloads',
  'pictures',
  'music',
  'videos',
];

/**
 * How a folder is remembered: "documents" for a main one, "~/Documents/Work" for any other, and
 * "disk:Stick/Films" on a disk, whose number is another one each time.
 */
export function entryOf(place) {
  const { path } = folders[place] ?? {};
  if (firstFavourites.includes(place) || place === 'home') return place;
  return path === undefined ? null : entryFor(path);
}
export function entryFor(path) {
  const disk = diskAt(path);
  return disk ? `disk:${disk.name}${path.slice(diskPath(disk.id).length)}` : `~/${path}`;
}

/** The path of an entry, or null when its disk is not there. */
export function pathOfEntry(entry) {
  if (entry.startsWith('~/')) return entry.slice(2);
  const disk = listDisks().find(
    ({ name }) => entry === `disk:${name}` || entry.startsWith(`disk:${name}/`),
  );
  return disk ? diskPath(disk.id) + entry.slice(5 + disk.name.length) : null;
}

/** The place of an entry: a folder of the system by its name, any other by its path. */
export function placeOfEntry(entry) {
  if (firstFavourites.includes(entry) || entry === 'home') return folders[entry] ? entry : null;
  const path = pathOfEntry(entry);
  return path === null ? null : placeAt(path);
}

export const nameOfEntry = (entry) => {
  const place = placeOfEntry(entry);
  return place ? folders[place].name : entry.slice(entry.lastIndexOf('/') + 1);
};

/** Folders that were open last. The main ones are in every list anyway. */
export function rememberFolder(place) {
  const entry = folders[place] && !folders[place].virtual && entryOf(place);
  if (!entry || !/[/:]/.test(entry)) return;
  // The names in a folder with a password stay in it.
  const { path } = folders[place];
  if ((vaultAround(path) ?? { path }).path !== path) return;
  const others = prefs.recentFolders.filter((one) => one !== entry);
  setPref('recentFolders', [entry, ...others].slice(0, 10));
}

/** Puts entries at a place in the list. Those that are there already move. */
export function putEntries(list, entries, at = list.length) {
  const before = list.slice(0, at).filter((one) => !entries.includes(one));
  const after = list.slice(at).filter((one) => !entries.includes(one));
  return [...before, ...entries, ...after];
}

/** The list after a folder was renamed or moved, with the folders inside it. */
export const carryEntries = (list, from, to) => {
  const [old, next] = [entryFor(from), entryFor(to)];
  return list.map((one) =>
    one === old || one.startsWith(`${old}/`) ? next + one.slice(old.length) : one,
  );
};
