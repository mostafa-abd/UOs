/** Which look each folder has: its view, order, groups, columns and sizes. */
import { prefs, setPref } from '../core/prefs.js';
import { diskOf, folderPath, folders } from '../data/folders.js';
import { carryLooks, lookOf, sortFiles, withLook } from '../data/file-order.js';
import { familyOf, families } from '../data/file-families.js';
import { openedAt } from '../data/file-history.js';
import { sizeOfFolder } from '../data/folder-sizes.js';
import { firstTag, tagPlace } from '../data/tags.js';
import { vaultAround } from '../data/vaults.js';
import { kindOf } from './previews.js';

/** Places that begin with another order than by name. */
const first = {
  downloads: { sort: 'modified', down: true, group: 'modified' },
  recents: { sort: 'opened', down: true, group: 'opened', columns: ['opened', 'where', 'kind'] },
};
const found = { sort: 'none', columns: ['where', 'modified', 'size'] };

/** A disk has another number each time, so its folders are remembered by its name. */
function keyOf(place) {
  const folder = folders[place];
  if (folder.virtual || ['trash', 'applications'].includes(place))
    return `:${folder.look ?? place}`;
  const path = folderPath(place);
  const disk = diskOf(place);
  // The names in a folder with a password stay in it, so all of it has one look.
  const around = vaultAround(path);
  if (around) return around.path;
  return disk ? path.replace(/^\/disk:\d+/, () => `/disk:${disk.name}`) : path;
}

export function lookFor(place) {
  const base = first[place] ?? (folders[place]?.virtual ? found : {});
  return lookOf(prefs.filesLooks, keyOf(place), prefs.filesLook, {
    view: prefs.filesView,
    ...base,
  });
}

/** The user chose something for this folder. Its view is the one that new folders open with. */
export function setLook(place, change) {
  setPref('filesLooks', withLook(prefs.filesLooks, keyOf(place), change));
  if (change.view) setPref('filesView', change.view);
}

/** Every folder looks like this one, also those that had a look of their own. */
export function useForAll(place) {
  const { sort, group, down, ...look } = lookFor(place);
  // The order in which a search or Recents comes means nothing anywhere else.
  setPref('filesLook', folders[place].virtual ? look : { ...look, sort, group, down });
  setPref('filesLooks', {});
}

/** A folder that was moved or renamed keeps its look. */
export function followLook(from, to) {
  const next = carryLooks(prefs.filesLooks, from, to);
  if (next !== prefs.filesLooks) setPref('filesLooks', next);
}

/** What sorting and grouping ask about a file. */
export const about = {
  kindOf,
  openedOf: (item) => openedAt(item),
  sizeOf: (item) => (item.kind === 'folder' ? sizeOfFolder(item) : (item.bytes ?? null)),
  tagOf: (item) => firstTag(item)?.name ?? '',
  tagPlace,
  familyOf: (item) => families[familyOf(item)],
};

/** The files of a folder as Files shows them. Hidden ones only come when they are wanted. */
export function shownItems(place, look = lookFor(place)) {
  const { items, hidden } = folders[place];
  const all = prefs.filesHidden && hidden?.length ? [...items, ...hidden] : items;
  return sortFiles(all, { ...look, foldersFirst: prefs.filesFoldersFirst }, about);
}
