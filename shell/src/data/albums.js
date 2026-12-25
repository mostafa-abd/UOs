/** Albums of Photos: names for lists of pictures. The files stay where they are. */

/** The next free number for an album. */
const nextId = (albums) => Math.max(0, ...albums.map(({ id }) => id)) + 1;

export const withAlbum = (albums, name, paths = []) => [
  ...albums,
  { id: nextId(albums), name: name.trim().slice(0, 80), paths: [...new Set(paths)] },
];
const change = (albums, id, how) =>
  albums.map((album) => (album.id === Number(id) ? { ...album, ...how(album) } : album));

export const renamed = (albums, id, name) =>
  change(albums, id, () => ({ name: name.trim().slice(0, 80) }));
export const withPhotos = (albums, id, paths) =>
  change(albums, id, (album) => ({ paths: [...new Set([...album.paths, ...paths])] }));
export const withoutPhotos = (albums, id, paths) =>
  change(albums, id, (album) => ({ paths: album.paths.filter((path) => !paths.includes(path)) }));

/** The folders right inside Pictures that have pictures in them: [[name, how many], …]. */
export function foldersOf(photos, top = 'Pictures') {
  const counts = new Map();
  for (const { path } of photos) {
    const parts = path.slice(top.length + 1).split('/');
    if (parts.length > 1) counts.set(parts[0], (counts.get(parts[0]) ?? 0) + 1);
  }
  return [...counts].sort(([a], [b]) => a.localeCompare(b));
}

/**
 * Which photos are chosen after a click. `list` is all paths in their order, `last` the one that
 * was clicked before. With `isRange`, everything between the two is chosen too.
 */
export function choose(list, chosen, path, { isRange = false, last = null } = {}) {
  const next = new Set(chosen);
  const [from, to] = [list.indexOf(last), list.indexOf(path)].sort((a, b) => a - b);
  if (isRange && from >= 0) list.slice(from, to + 1).forEach((one) => next.add(one));
  else if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}
