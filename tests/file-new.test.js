import assert from 'node:assert/strict';
import { test } from 'node:test';
import { newFileMenu } from '../shell/src/apps/file-new.js';
import {
  createFile,
  findItem,
  finishBatch,
  folders,
  newBatch,
  refOf,
  reverse,
} from '../shell/src/data/folders.js';

test('a new file gets a free name, and can be taken back', async () => {
  const before = folders.documents.items.length;
  const batch = newBatch();
  createFile('documents', 'document', batch);
  createFile('documents', 'document', batch);
  const made = await finishBatch(batch);
  assert.deepEqual(
    made.map((ref) => findItem(ref).name),
    ['untitled.docx', 'untitled 2.docx'],
  );
  for (const step of [...batch.steps].reverse()) await reverse(step, newBatch());
  assert.equal(folders.documents.items.length, before);
});

test('nothing new is made where nothing can be put', () => {
  assert.equal(createFile('trash', 'text', newBatch()), null);
  assert.equal(createFile('applications', 'text', newBatch()), null);
  assert.equal(refOf('trash', { id: 1 }), 'trash/1');
});

test('the menu offers each kind, for the folder that it belongs to', () => {
  const menu = newFileMenu('desktop');
  for (const kind of ['text', 'document', 'table', 'slides', 'markdown', 'empty'])
    assert.ok(menu.includes(`${kind}=desktop`), kind);
  assert.match(newFileMenu('desktop', true), /disabled/);
});
