/**
 * How the views of Files put files in order: sorting, groups, columns, and dates as people say
 * them. Nothing here knows the page or the computer.
 *
 * What a view needs to know of a file and is not in the file itself comes in `about`:
 * { kindOf(item), openedOf(item), sizeOf(item), tagOf(item) }.
 */
const names = new Intl.Collator('en', { numeric: true, sensitivity: 'base' });

export const byName = (a, b) => names.compare(a.name, b.name) || (a.name < b.name ? -1 : 1);

/** What files can be sorted and grouped by, as menus and columns name it. */
export const sortings = {
  name: 'Name',
  kind: 'Kind',
  opened: 'Last Opened',
  modified: 'Date Modified',
  created: 'Date Created',
  size: 'Size',
  tag: 'Tag',
};
const dates = ['opened', 'modified', 'created'];
/** The newest and the largest come first, names begin with A. */
export const startsDown = (by) => by === 'size' || dates.includes(by);

const isFolder = (item) => item.kind === 'folder';
const orderOfTags = ['red', 'orange', 'yellow', 'green', 'blue', 'purple'];

/** The value that a file is sorted by. Without one, it comes last in both directions. */
function valueOf(item, by, about) {
  if (by === 'kind') return about.kindOf(item);
  if (by === 'size') return about.sizeOf(item);
  if (by === 'opened') return about.openedOf(item);
  if (by === 'tag') {
    const place = orderOfTags.indexOf(item.tag);
    return place < 0 ? null : place;
  }
  return item[by] ? Number(item[by]) : null;
}

/** Returns a sorted copy. With `none` the files stay as they come, which searches use. */
export function sortFiles(items, { sort = 'name', down = startsDown(sort), foldersFirst }, about) {
  if (sort === 'none') return [...items];
  const way = down ? -1 : 1;
  const values = new Map(
    sort === 'name' ? [] : items.map((item) => [item, valueOf(item, sort, about)]),
  );
  const compare = (a, b) => {
    if (foldersFirst && isFolder(a) !== isFolder(b)) return isFolder(a) ? -1 : 1;
    if (sort === 'name') return way * byName(a, b);
    const [x, y] = [values.get(a), values.get(b)];
    if (x == null || y == null) return (x == null) - (y == null) || byName(a, b);
    const order = typeof x === 'string' ? names.compare(x, y) : x - y;
    return way * order || byName(a, b);
  };
  return [...items].sort(compare);
}

/* ---------- Dates ---------- */

const startOfDay = (date) => new Date(date.getFullYear(), date.getMonth(), date.getDate());
/** Whole days between two moments, by the calendar. */
export const daysBetween = (date, now) => Math.round((startOfDay(now) - startOfDay(date)) / 864e5);

const clock = { hour: 'numeric', minute: '2-digit' };
/** "Today, 3:12 PM", or the day in letters. `relative` is false for the day in every case. */
export function sayDate(value, now = new Date(), relative = true) {
  const date = new Date(value);
  if (!value || Number.isNaN(date.getTime())) return '--';
  const time = date.toLocaleTimeString('en-US', clock);
  const days = daysBetween(date, now);
  if (relative && days >= 0 && days < 2) return `${days ? 'Yesterday' : 'Today'}, ${time}`;
  const day = { day: 'numeric', month: 'short', year: 'numeric' };
  return `${date.toLocaleDateString('en-GB', day)}, ${time}`;
}

/** The heading that a day belongs to. */
export function dateGroup(value, now = new Date()) {
  if (!value) return 'No Date';
  const date = new Date(value);
  const days = daysBetween(date, now);
  if (days < 0) return 'Later';
  if (days < 1) return 'Today';
  if (days < 2) return 'Yesterday';
  if (days <= 7) return 'Previous 7 Days';
  if (days <= 30) return 'Previous 30 Days';
  if (date.getFullYear() === now.getFullYear())
    return date.toLocaleDateString('en-US', { month: 'long' });
  return String(date.getFullYear());
}

/* ---------- Groups ---------- */

export const groupings = { none: 'None', ...sortings };

const sizes = [
  [1e9, 'Over 1 GB'],
  [1e8, '100 MB to 1 GB'],
  [1e6, '1 MB to 100 MB'],
  [1e5, '100 KB to 1 MB'],
  [0, 'Under 100 KB'],
];
const plural = (kind) => (/s$|audio$|video$|text$/i.test(kind) ? kind : `${kind}s`);

function headingOf(item, by, about, now) {
  if (by === 'name') {
    const [first] = item.name.replace(/^[^\p{L}\p{N}]+/u, '').toUpperCase();
    if (!first) return '#';
    return /\p{N}/u.test(first) ? '0 – 9' : first.normalize('NFD')[0];
  }
  if (by === 'kind') return about.familyOf?.(item) ?? plural(about.kindOf(item));
  if (by === 'tag') return about.tagOf(item) || 'No Tag';
  if (by === 'size') {
    const size = about.sizeOf(item);
    if (size == null) return isFolder(item) ? 'Folders' : 'No Size';
    return sizes.find(([from]) => size >= from)[1];
  }
  return dateGroup(valueOf(item, by, about), now);
}

/**
 * Splits files into groups: [{ title, items }]. The groups follow what they are about, whatever
 * the files in them are sorted by.
 */
export function groupFiles(items, by, about, now = new Date()) {
  if (!by || by === 'none') return [{ title: '', items }];
  const groups = new Map();
  for (const item of sortFiles(items, { sort: by }, about)) {
    const title = headingOf(item, by, about, now);
    if (!groups.has(title)) groups.set(title, new Set());
    groups.get(title).add(item);
  }
  const isFirst = (title) => title === 'Folders';
  const titles = [...groups];
  if (by === 'kind') titles.sort(([a], [b]) => isFirst(b) - isFirst(a) || names.compare(a, b));
  return titles.map(([title, members]) => ({
    title,
    items: items.filter((item) => members.has(item)),
  }));
}

/* ---------- Columns of the list ---------- */

/** By id: the name, the width at first, and what it is sorted by. */
export const columns = {
  modified: { name: 'Date Modified', width: 158 },
  created: { name: 'Date Created', width: 158 },
  opened: { name: 'Last Opened', width: 158 },
  size: { name: 'Size', width: 74, end: true },
  kind: { name: 'Kind', width: 112 },
  tag: { name: 'Tag', width: 72 },
  where: { name: 'Where', width: 180, still: true },
};
export const firstColumns = ['modified', 'size', 'kind'];
export const NARROW = 48;
export const WIDE = 640;
/** The name takes what is left, and at least this much. */
const NAME = 150;

export const widthOf = (id, widths = {}) =>
  Math.max(NARROW, Math.min(WIDE, widths[id] ?? columns[id].width));

/** The columns for CSS. A name that the user gave a width keeps it. */
export function columnTracks(shown, widths = {}) {
  const name = widths.name ? `${Math.max(NAME, widths.name)}px` : `minmax(${NAME}px, 1fr)`;
  return [name, ...shown.map((id) => `${widthOf(id, widths)}px`)].join(' ');
}

/** Shows a column or takes it away. New ones come in the order that they always have. */
export function toggleColumn(shown, id) {
  if (shown.includes(id)) return shown.filter((one) => one !== id);
  const all = Object.keys(columns);
  const next = shown.findIndex((one) => all.indexOf(one) > all.indexOf(id));
  return next < 0 ? [...shown, id] : [...shown.slice(0, next), id, ...shown.slice(next)];
}

/** Puts a column before another one, or at the end. */
export function moveColumn(shown, id, before) {
  if (id === before) return shown;
  const rest = shown.filter((one) => one !== id);
  const at = before ? rest.indexOf(before) : rest.length;
  return at < 0 ? shown : [...rest.slice(0, at), id, ...rest.slice(at)];
}

/* ---------- The look of a folder ---------- */

/** So many folders keep a look of their own. The ones that were not changed for longest go first. */
const MOST = 400;

export const plainLook = {
  view: 'icons',
  sort: 'name',
  down: false,
  group: 'none',
  columns: firstColumns,
  widths: {},
  /** Size of icons and of text, in pixels, and how much room lies between icons. */
  size: 72,
  text: 13,
  gap: 50,
  /** Whether the list shows how much is in a folder. */
  sizes: false,
  /** Whether the names are beside the icons. */
  beside: false,
};

/** What a folder looks like: its own choices, then those for all folders, then the first ones. */
export const lookOf = (looks, key, all = {}, first = {}) => ({
  ...plainLook,
  ...first,
  ...all,
  ...looks[key],
});

/** Remembers a choice for one folder and forgets the oldest ones when there are too many. */
export function withLook(looks, key, change) {
  const { [key]: old, ...rest } = looks;
  const next = { ...rest, [key]: { ...old, ...change } };
  const keys = Object.keys(next);
  for (const one of keys.slice(0, Math.max(0, keys.length - MOST))) delete next[one];
  return next;
}

/** The looks after a folder was moved or renamed, with everything inside it. */
export function carryLooks(looks, from, to) {
  if (!from) return looks;
  const goes = (key) => key === from || key.startsWith(`${from}/`);
  if (!Object.keys(looks).some(goes)) return looks;
  return Object.fromEntries(
    Object.entries(looks).map(([key, look]) => [
      goes(key) ? to + key.slice(from.length) : key,
      look,
    ]),
  );
}
