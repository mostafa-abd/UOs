/**
 * A small stand-in for the files of a computer. Loading it makes the shell believe that it runs on
 * Universal OS, so it has to be the first import of a test.
 */
const folder = (items = {}) => ({ items, bytes: 0 });
const file = (bytes = 10) => ({ bytes });

export const root = folder({
  Desktop: folder(),
  Documents: folder({
    'IMG_1.jpg': file(),
    'IMG_2.jpg': file(),
    'Plan.odt': file(),
    Work: folder({ 'a.txt': file() }),
  }),
  Downloads: folder({ 'Plan.odt': file(99) }),
  Pictures: folder(),
});
export const trash = new Map();

const parts = (path) => path.split('/').filter(Boolean);
export const at = (path) => parts(path).reduce((node, name) => node?.items?.[name], root);
const split = (path) => [at(parts(path).slice(0, -1).join('/')), parts(path).at(-1)];
const need = (path) => {
  const node = at(path);
  if (!node) throw new Error('This item is not there any more');
  return node;
};
function free({ items }, name) {
  const [, base, end = ''] = name.match(/^(.*?)(\.[^.]+)?$/);
  let made = name;
  for (let count = 2; items[made]; count++) made = `${base} ${count}${end}`;
  return made;
}
function put(target, name, node) {
  const made = free(target, name);
  target.items[made] = node;
  return made;
}
function take(path) {
  const node = need(path);
  const [folder, name] = split(path);
  delete folder.items[name];
  return node;
}
const kinds = { jpg: 'picture', txt: 'text' };
const show = ([name, { items, bytes, tags = [], look }]) => ({
  ...{ name, kind: items ? 'folder' : (kinds[name.split('.')[1]] ?? 'file'), bytes },
  ...{ tags, look, modified: 1, created: 1 },
});

export const calls = [];
export const answers = {
  status: () => null,
  'files.path': (path) => `/home/live/${path}`,
  'files.list': (path) => Object.entries(need(path).items).map(show),
  'files.trashed': () => [...trash].map(([name, { node }]) => show([name, node])),
  'files.folder': (path, name) => put(need(path), name, folder()),
  'files.new': (path, kind) =>
    put(need(path), kind === 'text' ? 'untitled.txt' : 'untitled', file(0)),
  'files.rename': (path, name) => put(split(path)[0], name, take(path)),
  'files.move': (path, to, name) => put(need(to), name || parts(path).at(-1), take(path)),
  'files.copy': (path, to) => put(need(to), parts(path).at(-1), structuredClone(need(path))),
  'files.tags': (path, tags) => {
    need(path).tags = tags;
    return { apart: false };
  },
  'files.turn': (path, way) =>
    void (need(path).turns = [need(path).turns, way].filter(Boolean).join(' ')),
  'files.look': (path, look) => void (need(path).look = look || null),
  'files.trash': (path) => {
    const name = `${parts(path).at(-1)}~${trash.size}`;
    trash.set(name, { node: take(path), path });
    return { name, disk: null };
  },
  'files.eraseTrashed': (name) => void trash.delete(name),
  'files.putBack': (name) => {
    const { node, path } = trash.get(name);
    trash.delete(name);
    const [folder, old] = split(path);
    return [...parts(path).slice(0, -1), put(folder, old, node)].join('/');
  },
};
globalThis.host = {
  system: true,
  async call(name, ...args) {
    calls.push([name, ...args]);
    if (!answers[name]) throw new Error(`Nobody knows ${name}`);
    return answers[name](...args);
  },
  on() {},
};

/** What is in a folder, by name. */
export const names = (path) => Object.keys(need(path).items).sort();
