/** New names for many items at once, with no DOM. The end of a name, such as ".pdf", stays. */

const NUMBER_PLACES = [1, 2, 3, 4];

/** What can be done, and what each way starts with. */
export const batchWays = [
  ['replace', 'Replace text'],
  ['add', 'Add text'],
  ['number', 'Name and number'],
  ['case', 'Upper and lower case'],
];
export const batchDefaults = {
  way: 'replace',
  find: '',
  put: '',
  text: '',
  where: 'after',
  base: '',
  start: 1,
  places: 1,
  letters: 'words',
};

/** Splits "Plan.v2.odt" into "Plan.v2" and ".odt". The name of a folder has no end. */
export function splitName(name, isFolder = false) {
  const at = isFolder ? -1 : name.lastIndexOf('.');
  return at > 0 ? [name.slice(0, at), name.slice(at)] : [name, ''];
}

const cases = {
  lower: (text) => text.toLocaleLowerCase(),
  upper: (text) => text.toLocaleUpperCase(),
  first: (text) => text.slice(0, 1).toLocaleUpperCase() + text.slice(1).toLocaleLowerCase(),
  words: (text) =>
    text.replace(/[\p{L}\p{N}]+/gu, (word) => word[0].toLocaleUpperCase() + word.slice(1)),
};

/** Finds text whatever its case is, and puts other text there. No sign has a second meaning. */
const replaceAll = (text, find, put) =>
  find
    ? text.replace(new RegExp(find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'giu'), () => put)
    : text;

/** The new names of `items`, each { name, isFolder }, in the same order. */
export function newNames(items, wish) {
  const { way, find, put, text, where, base, letters } = { ...batchDefaults, ...wish };
  const start = Number.isFinite(Number(wish.start)) ? Math.max(0, Math.trunc(wish.start)) : 1;
  const places = NUMBER_PLACES.includes(Number(wish.places)) ? Number(wish.places) : 1;
  return items.map(({ name, isFolder }, i) => {
    const [body, end] = splitName(name, isFolder);
    if (way === 'replace') return replaceAll(body, find, put).trim() + end;
    if (way === 'add') return (where === 'before' ? text + body : body + text).trim() + end;
    if (way === 'case') return (cases[letters] ?? cases.words)(body) + end;
    return `${base.trim()} ${String(start + i).padStart(places, '0')}`.trim() + end;
  });
}

/**
 * Why these names cannot be used, or ''. `others` are the names in the folder that stay. Many
 * disks do not tell "a" from "A", so such names count as the same.
 */
export function problemWith(items, names, others = []) {
  const small = (name) => name.toLocaleLowerCase();
  const seen = new Set(others.map(small));
  for (const [i, name] of names.entries()) {
    const [body] = splitName(name, items[i].isFolder);
    if (!body) return 'A name would be empty.';
    if (name.startsWith('.')) return 'A name cannot begin with a dot.';
    if (name.includes('/')) return 'A name cannot have a slash in it.';
    if (new TextEncoder().encode(name).length > 250) return 'A name would be too long.';
    if (seen.has(small(name))) return `Two items would have the name “${name}”.`;
    seen.add(small(name));
  }
  return '';
}

/**
 * The single steps, as { index, name }. An item whose new name still belongs to another one of
 * them waits for that one. When they only trade their names, one gets a name for the meantime.
 */
export function stepsOf(oldNames, names) {
  const small = (name) => name.toLocaleLowerCase();
  const now = oldNames.map(small);
  const waiting = new Set(oldNames.keys());
  for (const i of [...waiting]) if (oldNames[i] === names[i]) waiting.delete(i);
  const steps = [];
  while (waiting.size) {
    const isFree = (i) => !now.some((name, other) => other !== i && name === small(names[i]));
    const next = [...waiting].find(isFree);
    if (next === undefined) {
      const [first] = waiting;
      const between = `renaming ${first + 1} ${oldNames[first]}`;
      steps.push({ index: first, name: between });
      now[first] = small(between);
      continue;
    }
    steps.push({ index: next, name: names[next] });
    now[next] = small(names[next]);
    waiting.delete(next);
  }
  return steps;
}
