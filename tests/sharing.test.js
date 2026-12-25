import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fitsMail, fitsNote } from '../shell/src/data/sharing.js';

const file = (name, bytes = 10, kind = 'file') => ({
  path: `Documents/${name}`,
  name,
  bytes,
  kind,
});
const folder = { path: 'Documents/Work', name: 'Work', kind: 'folder' };

test('only files go into a letter', () => {
  assert.ok(fitsMail([file('a.pdf'), file('b.zip')]));
  assert.ok(!fitsMail([file('a.pdf'), folder]) && !fitsMail([]));
});

test('a note takes pictures or one short text', () => {
  assert.ok(fitsNote([file('a.PNG'), file('b.jpg')]) && fitsNote([file('a.txt')]));
  for (const files of [
    [file('a.txt'), file('b.txt')],
    [file('a.jpg'), file('b.txt')],
    [file('a.txt', 1e6)],
    [file('a.pdf')],
    [{ ...folder, name: 'Work.png' }],
    Array.from({ length: 30 }, () => file('a.jpg')),
  ])
    assert.ok(!fitsNote(files), JSON.stringify(files[0]));
});
