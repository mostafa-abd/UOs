/** What the window for opening and saving files knows about names and kinds. */

const END = /.(\.[^.\s]+)$/;
export const endIn = (name) => name.match(END)?.[1].toLowerCase() ?? '';

/** Whether a file can be chosen. `ends` is a pattern for its name, or a function that is asked. */
export const fitsEnds = (entry, ends) =>
  !ends || (typeof ends === 'function' ? ends(entry) : ends.test(entry.name));

/**
 * A name without an end gets the one of the chosen kind, so every computer knows what it is.
 * `isExact` is for files that can be of no other kind.
 */
export const withKind = (name, end, isExact = false) =>
  !end || (isExact ? endIn(name) === end : endIn(name)) ? name : name + end;

/** Another kind changes the end that belongs to one of the kinds, and no other. */
export function changeKind(name, end, kinds) {
  const old = endIn(name);
  if (!end || old === end) return name;
  return kinds.some(([one]) => one === old) ? name.slice(0, -old.length) + end : name + end;
}

/** Why a file cannot be saved under this name, or nothing. With `dots` it may be a hidden one. */
export function problemOfName(name, items, dots = false) {
  if (!name) return 'Enter a name first.';
  if (dots ? ['.', '..'].includes(name) : name.startsWith('.'))
    return 'A name cannot begin with a dot or contain a slash.';
  if (name.includes('/')) return 'A name cannot begin with a dot or contain a slash.';
  const there = items.find((item) => item.name === name);
  return there?.kind === 'folder' ? 'A folder with this name already exists here.' : '';
}
