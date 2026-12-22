/** Sample file system shown by the Files app and the desktop. It lasts until the page closes. */
const doc = (name, label, color, size, preview) => ({
  name,
  kind: 'file',
  label,
  color,
  size,
  ...preview,
});
const folder = (name, target) => ({ name, kind: 'folder', target });
const picture = (name, target, size) => ({ name, kind: 'picture', target, size });
const installer = (name, target, size) => ({ name, kind: 'installer', target, size });

const plan = doc('System plan.odt', 'ODT', '#1c7fd6', '48 KB', {
  text: 'System plan\n\nOne light base for every computer. Apps from other systems are installed from one Store, and each of them lives in its own space.\n\nFirst release: the desktop, Linux apps, Windows apps and the Store.\nNext release: Android apps.',
});
const expenses = doc('Expenses.ods', 'ODS', '#23803c', '22 KB', {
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

export const folders = {
  home: {
    name: 'Home',
    items: [
      folder('Desktop', 'desktop'),
      folder('Documents', 'documents'),
      folder('Downloads', 'downloads'),
      folder('Pictures', 'pictures'),
    ],
  },
  desktop: { name: 'Desktop', items: [folder('Documents', 'documents')] },
  documents: { name: 'Documents', items: [plan, expenses, release] },
  downloads: {
    name: 'Downloads',
    items: [
      installer('npp-setup.exe', 'npp', '6 MB'),
      installer('7z-setup.exe', '7z', '2 MB'),
      doc('Lecture.mp4', 'MP4', '#d9541e', '310 MB', { video: true }),
    ],
  },
  pictures: {
    name: 'Pictures',
    items: [
      picture('Dunes.png', 'dunes', '3 MB'),
      picture('Tide.png', 'tide', '1 MB'),
      picture('Bloom.png', 'bloom', '1 MB'),
      picture('Meadow.png', 'meadow', '1 MB'),
    ],
  },
  trash: { name: 'Trash', items: [] },
};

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
const withId = (item) => ({ ...item, id: nextId++, created: item.created ?? new Date() });
for (const place of Object.values(folders)) place.items = place.items.map(withId);

/** This folder lists what is installed at the moment. The Files app says what that is. */
let applications = () => [];
export const listApplications = (list) => (applications = list);
folders.applications = {
  name: 'Applications',
  get items() {
    return applications();
  },
};

/** A reference is "folder/item", for example "documents/4". */
export const refOf = (place, item) => `${place}/${item.id}`;
export const placeOf = (ref) => ref.split('/')[0];

export function findItem(ref) {
  if (!ref) return null;
  const [place, id] = ref.split('/');
  return folders[place]?.items.find((item) => String(item.id) === id) ?? null;
}

export const isProtected = (item) =>
  item.kind === 'app' || (item.kind === 'folder' && builtIn.has(item.target));
export const parentOf = (place) =>
  place === 'home'
    ? null
    : (Object.keys(folders).find((id) =>
        folders[id].items.some((item) => item.kind === 'folder' && item.target === place),
      ) ?? null);

function freeName(place, name) {
  const taken = new Set(folders[place].items.map((item) => item.name));
  if (!taken.has(name)) return name;
  const [, base, end] = name.match(/^(.*?)(\.[^.]+)?$/);
  let count = 2;
  while (taken.has(`${base} ${count}${end ?? ''}`)) count++;
  return `${base} ${count}${end ?? ''}`;
}

export function createFolder(place) {
  const id = `folder-${nextId}`;
  const name = freeName(place, 'untitled folder');
  folders[id] = { name, items: [] };
  const item = withId(folder(name, id));
  folders[place].items.push(item);
  return refOf(place, item);
}

export function renameItem(ref, name) {
  const item = findItem(ref);
  const clean = name.trim().replaceAll('/', ':');
  if (!item || !clean || clean === item.name || isProtected(item)) return;
  item.name = freeName(placeOf(ref), clean);
  if (item.kind === 'folder') folders[item.target].name = item.name;
}

export function duplicateItem(ref) {
  const item = findItem(ref);
  if (!item || item.kind === 'folder') return null;
  const place = placeOf(ref);
  const [, base, end] = item.name.match(/^(.*?)(\.[^.]+)?$/);
  const copy = withId({ ...item, name: freeName(place, `${base} copy${end ?? ''}`) });
  folders[place].items.push(copy);
  return refOf(place, copy);
}

function move(ref, to, extra) {
  const item = findItem(ref);
  if (!item) return null;
  const from = folders[placeOf(ref)];
  from.items = from.items.filter((other) => other !== item);
  const moved = { ...item, ...extra, name: freeName(to, item.name) };
  folders[to].items.push(moved);
  return refOf(to, moved);
}

export function trashItem(ref) {
  const item = findItem(ref);
  if (!item || isProtected(item) || placeOf(ref) === 'trash') return null;
  return move(ref, 'trash', { from: placeOf(ref) });
}

export function putBack(ref) {
  const item = findItem(ref);
  if (!item || placeOf(ref) !== 'trash') return null;
  return move(ref, folders[item.from] ? item.from : 'home', { from: undefined });
}

export const emptyTrash = () => (folders.trash.items = []);

export function setTag(ref, tag) {
  const item = findItem(ref);
  if (item) item.tag = item.tag === tag ? null : tag;
}
