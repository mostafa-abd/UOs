import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  copyItem,
  createFolder,
  duplicateItem,
  emptyTrash,
  findItem,
  folders,
  moveItem,
  parentOf,
  putBack,
  refOf,
  renameItem,
  giveTag,
  trashItem,
} from '../shell/src/data/folders.js';

test('a file goes to the Trash and back to its folder', () => {
  const ref = refOf('documents', folders.documents.items[0]);
  const { name } = findItem(ref);
  const inTrash = trashItem(ref);
  assert.equal(findItem(ref), null);
  assert.equal(findItem(inTrash).name, name);
  assert.equal(findItem(putBack(inTrash)).name, name);
  assert.equal(folders.trash.items.length, 0);
});

test('names stay unique inside a folder', () => {
  const first = createFolder('documents');
  const second = createFolder('documents');
  assert.equal(findItem(second).name, 'untitled folder 2');
  renameItem(first, '  Work ');
  assert.equal(findItem(first).name, 'Work');
  assert.equal(folders[findItem(first).target].name, 'Work');
  assert.equal(parentOf(findItem(first).target), 'documents');
  const copy = duplicateItem(refOf('pictures', folders.pictures.items[0]));
  assert.equal(findItem(copy).name, 'Dunes copy.png');
});

test('the main folders cannot be renamed or thrown away', () => {
  const ref = refOf('home', folders.home.items[0]);
  renameItem(ref, 'Other');
  assert.equal(findItem(ref).name, 'Desktop');
  assert.equal(trashItem(ref), null);
});

test('tags switch on and off, and the Trash empties', () => {
  const ref = refOf('pictures', folders.pictures.items[0]);
  giveTag(ref, 'red', true);
  giveTag(ref, 'blue', true);
  assert.deepEqual(findItem(ref).tags, ['red', 'blue']);
  giveTag(ref, 'red', false);
  assert.deepEqual(findItem(ref).tags, ['blue']);
  trashItem(ref);
  emptyTrash();
  assert.equal(folders.trash.items.length, 0);
});

test('folders are copied with everything inside and never into themselves', () => {
  const outer = createFolder('documents');
  const inner = createFolder(findItem(outer).target);
  assert.throws(() => moveItem(outer, findItem(inner).target), /into itself/);
  const copy = findItem(copyItem(outer, 'pictures'));
  assert.equal(folders[copy.target].items.length, 1);
  assert.notEqual(folders[copy.target].items[0].target, findItem(inner).target);
  const moved = moveItem(outer, 'downloads');
  assert.equal(findItem(outer), null);
  assert.equal(parentOf(findItem(moved).target), 'downloads');
});
