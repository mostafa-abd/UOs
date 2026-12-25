/**
 * The folders that the Files app and the desktop show. On Universal OS itself they hold the
 * files of the user, see home-files.js. Anywhere else they hold samples until the page closes.
 *
 * Every change gives its result back, or a promise for it on the real system.
 */
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { diskAt } from './disks.js';
import { homeFiles } from './home-files.js';

const real = system && homeFiles();

/* ---------- Samples ---------- */

const doc = (name, label, color, size, preview) => ({
  name,
  kind: 'file',
  label,
  color,
  size,
  ...preview,
});
const folder = (name, target) => ({ name, kind: 'folder', target });
const picture = (name, target, size, days) => ({ name, kind: 'picture', target, size, days });
const installer = (name, target, size) => ({ name, kind: 'installer', target, size });

const plan = doc('System plan.odt', 'ODT', '#1c7fd6', '48 KB', {
  days: 1,
  text: 'System plan\n\nOne light base for every computer. Apps from other systems are installed from one Store, and each of them lives in its own space.\n\nFirst release: the desktop, Linux apps, Windows apps and the Store.\nNext release: Android apps.',
});
const expenses = doc('Expenses.ods', 'ODS', '#23803c', '22 KB', {
  days: 12,
  table: [
    ['Item', 'Month', 'Cost'],
    ['Test computer', 'October', '120'],
    ['Memory', 'October', '18'],
    ['Domain name', 'November', '12'],
    ['Disk', 'December', '35'],
    ['Total', '', '185'],
  ],
});
const release = doc('Release notes.txt', 'TXT', '#6b6f78', '4 KB', {
  text: 'Release notes\n\n- New dock with live previews of minimized windows\n- Desktops that slide\n- Quick Look for files',
});

const samples = {
  home: {
    name: 'Home',
    items: [
      folder('Desktop', 'desktop'),
      folder('Documents', 'documents'),
      folder('Downloads', 'downloads'),
      folder('Pictures', 'pictures'),
    ],
    hidden: [
      { ...doc('.profile', 'TXT', '#6b6f78', '1 KB', { text: '# Settings' }), hidden: true },
    ],
  },
  desktop: {
    name: 'Desktop',
    items: [{ ...folder('Documents', 'documents'), alias: true, original: 'Documents' }],
  },
  documents: { name: 'Documents', items: [plan, expenses, release] },
  downloads: {
    name: 'Downloads',
    items: [
      installer('npp-setup.exe', 'npp', '6 MB'),
      installer('7z-setup.exe', '7z', '2 MB'),
      doc('Lecture.mp4', 'MP4', '#d9541e', '310 MB', { video: true, days: 2 }),
    ],
  },
  pictures: {
    name: 'Pictures',
    items: [
      picture('Dunes.png', 'dunes', '3 MB', 1),
      picture('Tide.png', 'tide', '1 MB', 3),
      picture('Bloom.png', 'bloom', '1 MB', 20),
      picture('Meadow.png', 'meadow', '1 MB', 400),
    ],
  },
  trash: { name: 'Trash', items: [] },
};

/* ---------- Both ---------- */

export const folders = real ? real.folders : samples;
const builtIn = new Set([...Object.keys(folders), 'applications']);

export const tags = {
  red: ['Red', '#ff4b42'],
  orange: ['Orange', '#ff9a0a'],
  yellow: ['Yellow', '#ffcc02'],
  green: ['Green', '#33c759'],
  blue: ['Blue', '#0a84ff'],
  purple: ['Purple', '#af52de'],
};

let nextId = 1;
const factors = { KB: 1e3, MB: 1e6 };
/** The samples are from different days, so that there is something to sort. */
function withId(item) {
  const id = nextId++;
  const created = item.created ?? new Date(Date.now() - (item.days ?? 0) * 864e5);
  const [number, unit] = (item.size ?? '').split(' ');
  const bytes = item.bytes ?? (unit in factors ? Number(number) * factors[unit] : undefined);
  return { ...item, id, created, modified: item.modified ?? created, bytes };
}
if (!real)
  for (const place of Object.values(folders)) {
    place.items = place.items.map(withId);
    place.hidden = place.hidden?.map(withId) ?? [];
  }

/** Reads folders again. Samples never change by themselves. */
export const refreshFolders = (...places) => real?.refresh(...places) ?? Promise.resolve();
export const onFoldersChange = (listener) => real?.onChange(listener);
/** The disks that are open, each of them a place of its own. */
export const setDiskPlaces = (open) => real?.setDisks(open);
/** The disk that a place is on, or null for the disk of the system. */
export const diskOf = (place) => diskAt(folders[place]?.path);
/** False until the first list of a real folder has arrived. */
export const isLoaded = (place) => folders[place]?.loaded !== false;
/** The text of a file, or null while it is on its way. */
export const textOf = (item) =>
  item.text ?? (real && item.kind === 'text' ? real.textOf(item) : null);

/** This folder lists what is installed at the moment. The Files app says what that is. */
let applications = () => [];
export const listApplications = (list) => (applications = list);
folders.applications = {
  name: 'Applications',
  parent: null,
  get items() {
    return applications();
  },
};

/* ---------- Places that list files of other folders ---------- */

/** Hears { from, to } as two paths when a file or folder was renamed or moved. */
const movers = [];
export const onFileMove = (listener) => (real ? real.onMove(listener) : movers.push(listener));

/** Whether a folder of the samples has this item. The Trash and the list of apps do not count. */
const holds = (id, item) =>
  !folders[id].virtual &&
  !['trash', 'applications'].includes(id) &&
  (folders[id].items.includes(item) || folders[id].hidden?.includes(item));

/** Recents, a tag, or what a search has found. `about` is { name, look, … }. */
export function addPlace(id, about) {
  if (folders[id]) return;
  if (real) return real.addPlace(id, about);
  folders[id] = { items: [], hidden: [], parent: null, virtual: true, ...about };
}
/** Which files are listed there. Samples are given as they are, real ones as the bridge says. */
export function fillPlace(id, found) {
  if (real) return real.fillPlace(id, found);
  if (!folders[id]) return;
  const isThere = (item) => Object.keys(folders).some((place) => holds(place, item));
  Object.defineProperty(folders[id], 'items', {
    configurable: true,
    get: () => found.filter(isThere),
  });
}
/** Whether a place only lists files of other folders. */
export const isListing = (place) => Boolean(folders[place]?.virtual);
export const dropPlace = (id) => (real ? real.dropPlace(id) : delete folders[id]);

/** The folder that really has an item, also when it is chosen in Recents or in a search. */
export function holderOf(ref) {
  const place = placeOf(ref);
  if (!folders[place]?.virtual) return place;
  const item = findItem(ref);
  if (!item) return null;
  if (real) return real.reach(item.path.slice(0, Math.max(0, item.path.lastIndexOf('/'))));
  return Object.keys(folders).find((id) => holds(id, item)) ?? null;
}

/** The path of a folder inside the home folder, or on a disk. Samples get theirs from their names. */
export function folderPath(place) {
  if (real) return folders[place]?.path;
  const parent = parentOf(place);
  return parent ? joinPath(folderPath(parent), folders[place].name) : '';
}
const joinPath = (folder, name) => (folder ? `${folder}/${name}` : name);
export const pathOf = (ref) =>
  findItem(ref)?.path ?? joinPath(folderPath(holderOf(ref)), findItem(ref)?.name);

/** The folder at a path, also when it was never opened, or null. */
export function placeAt(path) {
  if (real) return real.reach(path);
  const isHere = (id) => !['trash', 'applications'].includes(id) && folderPath(id) === path;
  return Object.keys(folders).find(isHere) ?? null;
}

/** Looks for a file or folder by its path. Its folder is read first. Returns a reference or null. */
export async function findByPath(path) {
  const at = path.lastIndexOf('/');
  const place = placeAt(path.slice(0, Math.max(at, 0)));
  if (!place) return null;
  await refreshFolders(place);
  const all = [...(folders[place]?.items ?? []), ...(folders[place]?.hidden ?? [])];
  const item = all.find((other) => other.name === path.slice(at + 1));
  return item ? refOf(place, item) : null;
}

/** A reference is "folder/item", for example "documents/4". */
export const refOf = (place, item) => `${place}/${item.id}`;
export const placeOf = (ref) => ref.split('/')[0];

export function findItem(ref) {
  if (!ref) return null;
  const [place, id] = ref.split('/');
  const isIt = (item) => String(item.id) === id;
  return folders[place]?.items.find(isIt) ?? folders[place]?.hidden?.find(isIt) ?? null;
}

export const isProtected = (item) =>
  item.kind === 'app' || (item.kind === 'folder' && !item.alias && builtIn.has(item.target));
export const parentOf = (place) => {
  if (place === 'home') return null;
  if (folders[place]?.parent !== undefined) return folders[place].parent;
  const isIn = (id) =>
    !folders[id].virtual &&
    folders[id].items.some(
      (item) => item.kind === 'folder' && !item.alias && item.target === place,
    );
  return Object.keys(folders).find(isIn) ?? null;
};

/** The same for the folder that an item is in, also when a search has found it. */
export const wayOf = (place, item) => {
  const holder = holderOf(refOf(place, item));
  return holder ? wayTo(holder) : '--';
};

/** The names of the folders on the way to a place, for example "Home › Documents". */
export function wayTo(place) {
  const parent = parentOf(place);
  return parent ? `${wayTo(parent)} › ${folders[place].name}` : folders[place].name;
}

/**
 * Changes of many items take a batch as their last argument. The folders are then read once, in
 * `finishBatch`, which returns the references of all new items.
 */
export const newBatch = () => ({ places: new Set(), names: [], made: [] });
export const finishBatch = async (batch) => (real ? real.finish(batch) : batch.made);
/** Samples change at once, so a batch only collects what is new. */
const collect = (batch, ref) => (batch?.made.push(ref), ref);

const NEW_FOLDER = 'untitled folder';

function freeName(place, name) {
  const taken = new Set(folders[place].items.map((item) => item.name));
  if (!taken.has(name)) return name;
  const [, base, end] = name.match(/^(.*?)(\.[^.]+)?$/);
  let count = 2;
  while (taken.has(`${base} ${count}${end ?? ''}`)) count++;
  return `${base} ${count}${end ?? ''}`;
}

/** Puts an item into a folder of the samples and returns its reference. */
function add(place, item) {
  folders[place].items.push(item);
  return refOf(place, item);
}

export function createFolder(place) {
  if (real) return real.createFolder(place, NEW_FOLDER);
  const id = `folder-${nextId}`;
  const name = freeName(place, NEW_FOLDER);
  folders[id] = { name, items: [] };
  return add(place, withId(folder(name, id)));
}

export function renameItem(ref, name) {
  const item = findItem(ref);
  const clean = name.trim().replaceAll('/', ':');
  if (!item || !clean || clean === item.name || isProtected(item)) return;
  if (real) return real.rename(holderOf(ref), item, clean);
  const from = pathOf(ref);
  item.name = freeName(holderOf(ref), clean);
  if (item.kind === 'folder' && !item.alias) folders[item.target].name = item.name;
  movers.forEach((listener) => listener(from, pathOf(ref)));
}

/** A copy of a sample. A folder gets copies of everything inside it. */
function clone(item, name) {
  if (item.kind !== 'folder' || item.alias) return withId({ ...item, name });
  const id = `folder-${nextId}`;
  folders[id] = { name, items: [] };
  const copy = withId({ ...item, name, target: id });
  folders[id].items = folders[item.target].items.map((child) => clone(child, child.name));
  return copy;
}

export function duplicateItem(ref, batch) {
  const item = findItem(ref);
  if (!item || isProtected(item)) return null;
  const place = holderOf(ref);
  if (real) return real.duplicate(place, item, batch);
  const [, base, end] = item.name.match(/^(.*?)(\.[^.]+)?$/);
  return collect(batch, add(place, clone(item, freeName(place, `${base} copy${end ?? ''}`))));
}

/** A folder cannot go into itself or into a folder inside it. */
export function fitsInto(item, to) {
  for (let place = to; place; place = parentOf(place))
    if (item.kind === 'folder' && !item.alias && place === item.target) return false;
  return canHold(to);
}

/** Whether something can be put into a folder at all. */
const canHold = (to) =>
  Boolean(folders[to]) &&
  !folders[to].virtual &&
  !['trash', 'applications'].includes(to) &&
  !diskOf(to)?.readOnly;

const refuse = () => {
  throw new Error('A folder cannot be put into itself');
};

export function copyItem(ref, to, batch) {
  const item = findItem(ref);
  if (!item || item.kind === 'app') return null;
  if (!fitsInto(item, to)) return refuse();
  if (real) return real.copyTo(item, to, batch);
  return collect(batch, add(to, clone(item, freeName(to, item.name))));
}

/** Makes a second way to an item in another folder, or beside it. For an app that is a launcher. */
export function makeAlias(ref, to, batch) {
  const item = findItem(ref);
  if (!item || !canHold(to)) return null;
  if (item.kind === 'app') return makeLauncher(item.target, item.name, to, batch);
  if (item.kind === 'launcher') return copyItem(ref, to, batch);
  if (real) return real.makeAlias(item, to, batch);
  const [, base, end] = item.name.match(/^(.*?)(\.[^.]+)?$/);
  const isTaken = folders[to].items.some(({ name }) => name === item.name);
  const name = isTaken ? freeName(to, `${base} alias${end ?? ''}`) : item.name;
  const original = item.original ?? pathOf(ref);
  return collect(batch, add(to, withId({ ...item, name, alias: true, original, tag: null })));
}

/** Puts an app into a folder, where a double click starts it. */
export function makeLauncher(app, name, to, batch) {
  if (!canHold(to)) return null;
  if (real) return real.makeLauncher(app, name, to, batch);
  const file = freeName(to, `${name.replaceAll('/', ':')}${LAUNCHER}`);
  const item = { name: file, kind: 'launcher', target: app, app, size: '--' };
  return collect(batch, add(to, withId(item)));
}

/** The end of a launcher's name. It is not shown, and it stays when the launcher is renamed. */
export const LAUNCHER = '.desktop';
const noEnd = ['folder', 'app', 'launcher'];
/** The name as it is shown. It is always the beginning of the real one. */
export function titleOf({ name, kind }) {
  if (kind === 'launcher' && name.endsWith(LAUNCHER)) return name.slice(0, -LAUNCHER.length);
  if (prefs.filesEndings !== false || noEnd.includes(kind)) return name;
  return name.replace(/(.)\.[A-Za-z0-9]{1,5}$/, '$1');
}

export function moveItem(ref, to, batch) {
  const item = findItem(ref);
  if (!item || isProtected(item)) return null;
  if (!fitsInto(item, to)) return refuse();
  if (holderOf(ref) === to) return ref;
  if (real) return real.moveTo(holderOf(ref), item, to, batch);
  const from = pathOf(ref);
  const moved = move(ref, to);
  movers.forEach((listener) => listener(from, pathOf(moved)));
  return collect(batch, moved);
}

function move(ref, to, extra) {
  const item = findItem(ref);
  const from = folders[holderOf(ref)];
  from.items = from.items.filter((other) => other !== item);
  return add(to, { ...item, ...extra, name: freeName(to, item.name) });
}

export function trashItem(ref, batch) {
  const item = findItem(ref);
  if (!item || isProtected(item) || placeOf(ref) === 'trash') return null;
  if (real) return real.trash(holderOf(ref), item, batch);
  return move(ref, 'trash', { from: holderOf(ref) });
}

/** Deletes an item for good, where a disk has no Trash. */
export function eraseItem(ref, batch) {
  const item = findItem(ref);
  return item && !isProtected(item) && real ? real.erase(holderOf(ref), item, batch) : null;
}

export function putBack(ref, batch) {
  const item = findItem(ref);
  if (!item || placeOf(ref) !== 'trash') return null;
  if (real) return real.putBack(item, batch);
  return move(ref, folders[item.from] ? item.from : 'home', { from: undefined });
}

export const emptyTrash = () => (real ? real.emptyTrash() : void (folders.trash.items = []));

export function setTag(ref, tag, batch) {
  const item = findItem(ref);
  if (!item) return;
  const next = item.tag === tag ? null : tag;
  if (real) return real.setTag(holderOf(ref), item, next, batch);
  item.tag = next;
}
