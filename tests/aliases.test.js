import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  copyItem,
  createFolder,
  findByPath,
  findItem,
  folderPath,
  folders,
  isProtected,
  makeAlias,
  makeLauncher,
  moveItem,
  parentOf,
  pathOf,
  placeAt,
  refOf,
  renameItem,
  titleOf,
  trashItem,
} from '../shell/src/data/folders.js';

const refTo = (place, name) =>
  refOf(
    place,
    folders[place].items.find((item) => item.name === name),
  );

test('an alias opens the same thing and never takes its original along', () => {
  const plan = refTo('documents', 'System plan.odt');
  const beside = findItem(makeAlias(plan, 'documents'));
  assert.equal(beside.name, 'System plan alias.odt');
  assert.equal(beside.original, 'Documents/System plan.odt');
  const onDesktop = makeAlias(plan, 'desktop');
  assert.equal(findItem(onDesktop).name, 'System plan.odt');
  const second = makeAlias(onDesktop, 'home');
  assert.equal(findItem(second).original, 'Documents/System plan.odt');
  trashItem(onDesktop);
  assert.ok(findItem(plan));
});

test('an alias of a main folder is an item like any other', async () => {
  const ref = refTo('desktop', 'Documents');
  assert.equal(isProtected(findItem(ref)), false);
  assert.equal(parentOf('documents'), 'home');
  // Into the folder that it leads to, because it is only a sign to it.
  const moved = await moveItem(ref, 'documents');
  assert.equal(findItem(moved).target, 'documents');
  renameItem(moved, 'My work');
  assert.equal(folders.documents.name, 'Documents');
  const copy = findItem(copyItem(moved, 'desktop'));
  assert.deepEqual([copy.alias, copy.target], [true, 'documents']);
});

test('a launcher names an app and shows no end', () => {
  const ref = makeLauncher('notes', 'Notes', 'desktop');
  assert.equal(findItem(ref).target, 'notes');
  assert.equal(findItem(ref).name, 'Notes.desktop');
  assert.equal(titleOf(findItem(ref)), 'Notes');
  assert.equal(titleOf({ kind: 'file', name: 'other.desktop' }), 'other.desktop');
  assert.equal(findItem(makeLauncher('notes', 'Notes', 'desktop')).name, 'Notes 2.desktop');
  assert.equal(makeLauncher('notes', 'Notes', 'trash'), null);
  const app = findItem(makeAlias(ref, 'documents'));
  assert.deepEqual([app.kind, app.target], ['launcher', 'notes']);
});

test('files are found by their path', async () => {
  const folder = createFolder('documents');
  const { target } = findItem(folder);
  assert.equal(folderPath(target), 'Documents/untitled folder');
  assert.equal(placeAt('Documents/untitled folder'), target);
  assert.equal(placeAt(''), 'home');
  assert.equal(placeAt('Nowhere'), null);
  const inner = copyItem(refTo('pictures', 'Dunes.png'), target);
  assert.equal(pathOf(inner), 'Documents/untitled folder/Dunes.png');
  assert.equal(await findByPath(pathOf(inner)), inner);
  assert.equal(await findByPath('Documents/none.txt'), null);
});

test('an alias that is a file shows the name of its original', () => {
  const alias = { kind: 'file', link: true, name: 'Plan.odt.desktop' };
  assert.equal(titleOf(alias), 'Plan.odt');
  assert.equal(titleOf({ ...alias, kind: 'folder', name: 'Work.desktop' }), 'Work');
});
