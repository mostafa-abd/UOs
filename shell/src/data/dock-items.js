/** What the dock keeps on both of its sides, with no DOM. */

/** These stay in the dock, as the way back to everything else. */
export const FIXED = ['files', 'apps'];

/** The files and folders beside the Trash, until somebody chooses others. */
export const FIRST_FILES = [{ path: 'Downloads', name: 'Downloads', kind: 'folder' }];

/**
 * Puts a value into a list, in front of what is at `place` now. Without a place it goes to the
 * end. A value that is there already moves, and `same` says when two are the same.
 */
export function putAt(list, value, place = list.length, same = Object.is) {
  const before = list.slice(0, place).filter((other) => !same(other, value));
  const after = list.slice(place).filter((other) => !same(other, value));
  return [...before, value, ...after];
}

export const samePath = (a, b) => a.path === b.path;

/** What is kept of a file. Its icon needs no more, also before its folder was read. */
export const entryOf = ({ name, kind }, path) => ({ path, name, kind });
