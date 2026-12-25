import assert from 'node:assert/strict';
import { test } from 'node:test';
import { leftOut, tuckedSigns, withHidden } from '../shell/src/data/overflow.js';

const app = (key, more) => ({ key, kind: 'app', ...more });

test('the dock leaves out what is not open first, from the end', () => {
  const items = [
    app('files', { isFixed: true }),
    app('apps', { isFixed: true }),
    app('mail'),
    app('notes', { isOpen: true }),
    app('music'),
    { key: 'window calendar', kind: 'window' },
    { key: 'file Downloads', kind: 'file' },
  ];
  assert.equal(leftOut(items, 7).size, 0);
  assert.deepEqual([...leftOut(items, 6)], ['music']);
  assert.deepEqual([...leftOut(items, 4)], ['music', 'mail', 'file Downloads']);
  assert.deepEqual([...leftOut(items, 2)].slice(3), ['notes', 'window calendar']);
  assert.equal(leftOut(items, 0).has('files'), false, 'the way to everything else stays');
});

test('what the dock hides keeps its place when another icon moves', () => {
  const before = ['files', 'apps', 'mail', 'notes', 'music', 'maps'];
  const hidden = new Set(['mail', 'music', 'maps']);
  assert.deepEqual(withHidden(before, ['files', 'apps', 'notes'], hidden), before);
  // One that was out of sight was dropped at the end of those that can be seen.
  assert.deepEqual(
    withHidden(['a', 'b', 'c', 'd', 'e'], ['a', 'b', 'e'], new Set(['c', 'd', 'e'])),
    ['a', 'b', 'e', 'c', 'd'],
  );
  assert.deepEqual(withHidden(['a', 'b', 'c'], ['a', 'c', 'b'], new Set(['c'])), ['a', 'c', 'b']);
  // One that was dragged out is gone, although others are hidden.
  assert.deepEqual(withHidden(['a', 'b', 'c'], ['a'], new Set(['c'])), ['a', 'c']);
});

test('signs of the menu bar go behind the arrow until the rest fits', () => {
  const signs = [
    { id: 'recording', width: 60 },
    { id: 'access', width: 30, rank: 1 },
    { id: 'wifi', width: 40, rank: 3 },
    { id: 'monitor', width: 100, rank: 2 },
    { id: 'clock', width: 120 },
  ];
  assert.equal(tuckedSigns(signs, 350, 30).size, 0);
  assert.deepEqual([...tuckedSigns(signs, 349, 30)], ['access', 'monitor']);
  assert.deepEqual([...tuckedSigns(signs, 100, 30)], ['access', 'monitor', 'wifi']);
});
