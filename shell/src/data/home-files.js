/**
 * The real files of the user, as the shell shows them. The computer keeps the files. This is
 * only a copy of the lists, read again when a folder opens and after every change.
 */
import { call } from '../core/system.js';

const TRASH = '.local/share/Trash/files';

/** The folders that every user has: name and path inside the home folder. */
const places = {
  home: ['Home', ''],
  desktop: ['Desktop', 'Desktop'],
  documents: ['Documents', 'Documents'],
  downloads: ['Downloads', 'Downloads'],
  pictures: ['Pictures', 'Pictures'],
  music: ['Music', 'Music'],
  videos: ['Videos', 'Videos'],
  trash: ['Trash', TRASH],
};

export const formatBytes = (bytes) => {
  if (bytes < 1000) return `${bytes} byte${bytes === 1 ? '' : 's'}`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1000;
  while (value >= 999.5 && units.length > 1) {
    value /= 1000;
    units.shift();
  }
  return `${value < 10 && units[0] !== 'KB' ? value.toFixed(1) : Math.round(value)} ${units[0]}`;
};

const join = (folder, name) => (folder ? `${folder}/${name}` : name);

/** The end of a name, such as "PDF", with nothing in it that markup could notice. */
export const endOf = (name) => name.match(/.\.([A-Za-z0-9]{1,5})$/)?.[1].toUpperCase() ?? '';

let home = null;
let homeKnown = null;

/** Finds out once where the home folder is, so that pictures and music have an address. */
export const findHome = () =>
  (homeKnown ??= call('files.path', '').then(
    (path) => (home = path),
    () => (homeKnown = null),
  ));

/** The address of a file for the page. Every special character in a name is encoded. */
export const fileUrl = (path) =>
  home === null
    ? ''
    : `file://${join(home.replace(/\/$/, ''), path).split('/').map(encodeURIComponent).join('/')}`;

export function homeFiles() {
  const folders = {};
  const byPath = new Map();
  const listeners = [];
  let nextId = 1;

  const addFolder = (id, name, path, parent) => {
    folders[id] = { name, path, parent, items: [], loaded: false, error: null, ids: new Map() };
    if (id !== 'trash') byPath.set(path, id);
    return id;
  };
  for (const [id, [name, path]] of Object.entries(places))
    addFolder(id, name, path, ['home', 'trash'].includes(id) ? null : 'home');

  const changed = () => listeners.forEach((listener) => listener());

  const placeAt = (path, name, parent) =>
    byPath.get(path) ?? addFolder(`folder-${nextId++}`, name, path, parent);

  /** An item keeps its number as long as it keeps its name, so the selection survives. */
  function accept(place, found) {
    const folder = folders[place];
    const before = new Map(folder.items.map((item) => [item.name, item]));
    const items = found.map((entry) => {
      const { name, kind, bytes, modified, created, tag } = entry;
      const path = join(folder.path, name);
      const mark = [kind, bytes, modified, tag].join();
      const old = before.get(name);
      if (old?.mark === mark) return old;
      if (!folder.ids.has(name)) folder.ids.set(name, nextId++);
      const item = { id: folder.ids.get(name), name, kind, path, mark, tag: tag || null };
      Object.assign(item, { created: new Date(created), modified: new Date(modified) });
      if (kind === 'folder') {
        // A folder in the Trash is not opened, so it needs no place of its own.
        item.target = place === 'trash' ? null : placeAt(path, name, place);
        return item;
      }
      return Object.assign(item, { bytes, size: formatBytes(bytes), label: endOf(name) });
    });
    const same =
      items.length === folder.items.length && items.every((x, i) => x === folder.items[i]);
    const news = !same || !folder.loaded || folder.error;
    Object.assign(folder, { items, loaded: true, error: null });
    return Boolean(news);
  }

  const latest = new Map();

  /** Reads folders again. The listeners hear about it once, and only when something changed. */
  async function refresh(...ids) {
    const wanted = [...new Set(ids)].filter((id) => folders[id]?.path !== undefined);
    const results = await Promise.all([
      ...wanted.map(async (id) => {
        const turn = (latest.get(id) ?? 0) + 1;
        latest.set(id, turn);
        try {
          const list = await (id === 'trash'
            ? call('files.trashed')
            : call('files.list', folders[id].path));
          // A later question already has the newer answer.
          return latest.get(id) === turn && accept(id, list);
        } catch (error) {
          if (latest.get(id) !== turn || folders[id].error === error.message) return false;
          Object.assign(folders[id], { error: error.message, items: [] });
          return true;
        }
      }),
      findHome(),
    ]);
    if (results.slice(0, -1).some(Boolean)) changed();
  }

  /** After a folder moved, everything inside it is found at its new path. */
  function moveFolder(from, to, parent) {
    for (const [id, folder] of Object.entries(folders)) {
      if (id === 'trash' || !(folder.path === from || folder.path?.startsWith(`${from}/`)))
        continue;
      byPath.delete(folder.path);
      if (folder.path === from) {
        folder.name = to.slice(to.lastIndexOf('/') + 1);
        folder.parent = parent;
      }
      folder.path = to + folder.path.slice(from.length);
      byPath.set(folder.path, id);
      for (const item of folder.items) item.path = join(folder.path, item.name);
    }
  }

  const refByName = (place, name) => {
    const item = folders[place].items.find((other) => other.name === name);
    return item ? `${place}/${item.id}` : null;
  };

  const texts = new WeakMap();

  return {
    folders,
    refresh,
    onChange: (listener) => listeners.push(listener),

    async createFolder(place, name) {
      const made = await call('files.folder', folders[place].path, name);
      await refresh(place);
      return refByName(place, made);
    },

    async rename(place, item, name) {
      const made = await call('files.rename', item.path, name);
      const { ids, path } = folders[place];
      ids.set(made, item.id);
      ids.delete(item.name);
      if (item.kind === 'folder') moveFolder(item.path, join(path, made), place);
      await refresh(place);
    },

    async duplicate(place, item) {
      const made = await call('files.duplicate', item.path);
      await refresh(place);
      return refByName(place, made);
    },

    async copyTo(item, to) {
      const made = await call('files.copy', item.path, folders[to].path);
      await refresh(to);
      return refByName(to, made);
    },

    async moveTo(place, item, to) {
      const made = await call('files.move', item.path, folders[to].path);
      if (item.kind === 'folder') moveFolder(item.path, join(folders[to].path, made), to);
      await refresh(place, to);
      return refByName(to, made);
    },

    async trash(place, item) {
      await call('files.trash', item.path);
      await refresh(place, 'trash');
    },

    async putBack(item) {
      await call('files.putBack', item.name);
      await refresh('trash', ...Object.keys(folders).filter((id) => folders[id].loaded));
    },

    /** What could not be deleted is still in the list afterwards. */
    emptyTrash: () => call('files.emptyTrash').finally(() => refresh('trash')),

    async setTag(place, item, tag) {
      await call('files.tag', item.path, tag ?? '');
      await refresh(place);
    },

    /** The beginning of a text file, or null until it has arrived. */
    textOf(item) {
      if (texts.has(item)) return texts.get(item);
      texts.set(item, null);
      call('files.text', item.path)
        .catch((error) => error.message)
        .then((text) => (texts.set(item, text.slice(0, 50_000)), changed()));
      return null;
    },
  };
}
