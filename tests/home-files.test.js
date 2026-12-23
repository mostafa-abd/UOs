import assert from 'node:assert/strict';
import { test } from 'node:test';

/** A small stand-in for the computer: paths with their kind. The Trash remembers old places. */
const disk = new Map([
  ['Desktop', 'folder'],
  ['Documents', 'folder'],
  ['Documents/Work', 'folder'],
  ['Documents/Work/Deep', 'folder'],
  ['Documents/Work/Deep/a.txt', 'text'],
  ['Documents/<b>x.pdf', 'file'],
  ['Pictures', 'folder'],
  ['Pictures/صورة 100% #1.jpg', 'picture'],
]);
const trash = new Map();
const parent = (path) => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '');
const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
const join = (folder, name) => (folder ? `${folder}/${name}` : name);
const about = ([path, kind]) => ({
  name: nameOf(path),
  kind,
  bytes: 1500,
  modified: 1,
  created: 1,
});
const free = (path) => (disk.has(path) ? free(`${path} 2`) : path);
const inside = (path) => [...disk].filter(([p]) => p === path || p.startsWith(`${path}/`));
function put(from, to, keep) {
  const target = free(to);
  for (const [path, kind] of inside(from)) {
    if (!keep) disk.delete(path);
    disk.set(target + path.slice(from.length), kind);
  }
  return nameOf(target);
}

const does = {
  status: () => null,
  'files.path': () => '/home/live',
  'files.list': (path) => {
    if (path && disk.get(path) !== 'folder') throw new Error('This item is not there any more');
    return [...disk].filter(([p]) => p && parent(p) === path).map(about);
  },
  'files.trashed': () => [...trash.values()].map(about),
  'files.folder': (path, name) => {
    const made = free(join(path, name));
    disk.set(made, 'folder');
    return nameOf(made);
  },
  'files.rename': (path, name) => put(path, join(parent(path), name)),
  'files.duplicate': (path) => put(path, `${path} copy`, true),
  'files.copy': (path, to) => put(path, join(to, nameOf(path)), true),
  'files.move': (path, to) => put(path, join(to, nameOf(path))),
  'files.trash': (path) => {
    trash.set(nameOf(path), [path, disk.get(path)]);
    disk.delete(path);
  },
  'files.putBack': (name) => {
    disk.set(...trash.get(name));
    trash.delete(name);
  },
  'files.emptyTrash': () => trash.clear(),
  'files.text': () => 'hello',
};
globalThis.host = {
  system: true,
  call: async (name, ...args) => does[name](...args),
  on: () => {},
};

const files = await import('../shell/src/data/folders.js');
const { formatBytes } = await import('../shell/src/data/home-files.js');
const { largePreview, smallPicture } = await import('../shell/src/apps/previews.js');
const { folders, findItem, refOf } = files;

const refTo = (place, name) => {
  const item = folders[place].items.find((other) => other.name === name);
  return item && refOf(place, item);
};
const open = async (place, name) => {
  const { target } = findItem(refTo(place, name));
  await files.refreshFolders(target);
  return target;
};

test('real folders open at any depth and keep their items after a rename', async () => {
  assert.equal(files.isLoaded('documents'), false);
  await files.refreshFolders('home', 'documents');
  assert.equal(folders.home.items[0].target, 'desktop');
  const work = await open('documents', 'Work');
  const deep = await open(work, 'Deep');
  assert.equal(files.wayTo(deep), 'Home › Documents › Work › Deep');

  const ref = refTo('documents', 'Work');
  await files.renameItem(ref, 'Job');
  assert.equal(findItem(ref).name, 'Job');
  assert.equal(findItem(ref).target, work);
  await files.refreshFolders(deep);
  assert.equal(folders[deep].items[0].path, 'Documents/Job/Deep/a.txt');
});

test('new, copied and moved items are found by their new names', async () => {
  const made = await files.createFolder('documents');
  assert.equal(findItem(made).name, 'untitled folder');
  const copy = await files.copyItem(refTo('documents', 'Job'), findItem(made).target);
  assert.equal(findItem(copy).name, 'Job');
  assert.throws(() => files.moveItem(made, findItem(copy).target), /into itself/);
  const moved = await files.moveItem(made, 'desktop');
  assert.equal(files.parentOf(findItem(moved).target), 'desktop');
  assert.equal(findItem(copy).path, 'Desktop/untitled folder/Job');
});

test('the Trash gives items back or deletes them for good', async () => {
  await files.trashItem(refTo('documents', '<b>x.pdf'));
  assert.equal(folders.trash.items.length, 1);
  await files.putBack(refTo('trash', '<b>x.pdf'));
  assert.equal(folders.trash.items.length, 0);
  assert.ok(refTo('documents', '<b>x.pdf'));
  await files.trashItem(refTo('documents', '<b>x.pdf'));
  await files.emptyTrash();
  assert.equal(folders.trash.items.length, 0);
});

test('a folder that is gone says so, and the main folders stay protected', async () => {
  const { target } = findItem(refTo('documents', 'Job'));
  for (const [path] of inside('Documents/Job')) disk.delete(path);
  await files.refreshFolders(target);
  assert.equal(folders[target].error, 'This item is not there any more');
  assert.equal(files.trashItem(refTo('home', 'Desktop')), null);
});

test('names from outside are safe in addresses and markup', async () => {
  await files.refreshFolders('pictures');
  const picture = folders.pictures.items[0];
  const address = 'file:///home/live/Pictures/%D8%B5%D9%88%D8%B1%D8%A9%20100%25%20%231.jpg';
  assert.ok(smallPicture(picture).includes(`"${address}"`));
  const html = largePreview({ kind: 'file', name: '<b>x.pdf', size: '2 KB', path: 'x' });
  assert.ok(!html.includes('<b>') && html.includes('PDF document'));
  assert.equal(formatBytes(1), '1 byte');
  assert.equal(formatBytes(48_300), '48 KB');
  assert.equal(formatBytes(3_140_000), '3.1 MB');
  assert.equal(formatBytes(999_900), '1.0 MB');
});
