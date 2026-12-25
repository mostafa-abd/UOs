/** What to do with things that were dropped from another app. No page here, so tests can use it. */

/** What comes without a place goes through the memory of the page. */
export const LARGEST = 32 * 1024 * 1024;

/** A name that every disk can hold. */
export const goodName = (name) =>
  String(name)
    .replace(/[/\\:*?"<>|\p{Cc}]/gu, '-')
    .replace(/^\.+/, '')
    .trim() || 'File';

/**
 * Sorts what was dropped. `places` is the answer of the bridge for each file: { path, outside }.
 * `known` are files of the user, `outside` lie elsewhere on the computer, and `loose` have no place.
 */
export function sortDropped(files, places) {
  const sorted = { known: [], outside: [], loose: [] };
  files.forEach((file, at) => {
    const { path, outside } = places[at] ?? {};
    if (path) sorted.known.push(path);
    else sorted[outside ? 'outside' : 'loose'].push({ file, at });
  });
  return sorted;
}
