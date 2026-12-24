import assert from 'node:assert/strict';
import { test } from 'node:test';
import { entryOf, putAt, samePath } from '../shell/src/data/dock-items.js';

test('an app goes to its place in the dock, and moves when it is there already', () => {
  const dock = ['files', 'apps', 'mail', 'notes'];
  assert.deepEqual(putAt(dock, 'gimp'), [...dock, 'gimp']);
  assert.deepEqual(putAt(dock, 'gimp', 2), ['files', 'apps', 'gimp', 'mail', 'notes']);
  assert.deepEqual(putAt(dock, 'notes', 2), ['files', 'apps', 'notes', 'mail']);
  assert.deepEqual(putAt(dock, 'mail', 4), ['files', 'apps', 'notes', 'mail']);
  assert.deepEqual(putAt(dock, 'mail', 2), dock);
  assert.deepEqual(putAt([], 'mail', 3), ['mail']);
});

test('a file is in the dock once, whatever it was called before', () => {
  const files = [
    { path: 'Downloads', name: 'Downloads', kind: 'folder' },
    { path: 'Documents/a.txt', name: 'a.txt', kind: 'text' },
  ];
  const again = entryOf({ name: 'a.txt', kind: 'text', id: 4, bytes: 9 }, 'Documents/a.txt');
  assert.deepEqual(again, files[1]);
  assert.deepEqual(putAt(files, again, 0, samePath), [files[1], files[0]]);
});
