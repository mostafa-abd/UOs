import assert from 'node:assert/strict';
import { test } from 'node:test';
import { namedFiles, ownActions, realActions } from '../shell/src/data/dock-actions.js';

test('an app of the shell opens before its action, and a tool needs no window', () => {
  assert.deepEqual(ownActions('notes'), [
    { name: 'New Note', action: 'dock:do', value: 'notes:new notes' },
  ]);
  assert.equal(ownActions('screenshot')[0].value, 'capture:picture');
  assert.deepEqual(ownActions('linux-org.x.Y'), []);
});

test('a real app has the actions of its entry', () => {
  const all = realActions('linux-org.x.Y', [{ id: 'new', name: 'New' }]);
  assert.deepEqual(all, [{ name: 'New', action: 'dock:act', value: 'linux-org.x.Y new' }]);
  assert.equal(realActions('terminal').length, 1);
});

test('files with one name are told apart by their folder', () => {
  const files = ['Documents/a.txt', 'Money/2026/a.txt', 'b.txt'].map((path) => ({
    path,
    name: path.split('/').at(-1),
  }));
  assert.deepEqual(
    namedFiles(files).map(({ label }) => label),
    ['a.txt — Documents', 'a.txt — 2026', 'b.txt'],
  );
});
