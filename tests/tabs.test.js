import assert from 'node:assert/strict';
import { test } from 'node:test';
import { keysOf } from '../shell/src/core/keys.js';
import { addTab, keepTabs, moveItem, removeTab, takeTabs } from '../shell/src/core/tab-list.js';
import { findPage } from '../shell/src/data/sample-pages.js';

const tabs = [{ id: 1 }, { id: 2 }, { id: 3 }];
const ids = (list) => list.map((tab) => tab.id);

test('a new tab opens next to the one in front', () => {
  assert.deepEqual(ids(addTab(tabs, 1, { id: 9 })), [1, 9, 2, 3]);
  assert.deepEqual(ids(addTab(tabs, 3, { id: 9 })), [1, 2, 3, 9]);
});

test('closing a tab shows the next one, or the one before it at the end', () => {
  assert.equal(removeTab(tabs, 2).next.id, 3);
  assert.equal(removeTab(tabs, 3).next.id, 2);
  assert.equal(removeTab([{ id: 1 }], 1).next, null);
});

test('tabs change places', () => {
  assert.deepEqual(ids(moveItem(tabs, 0, 2)), [2, 3, 1]);
  assert.deepEqual(ids(moveItem(tabs, 2, 0)), [3, 1, 2]);
});

test('tabs come back after a restart, and the same one is in front', () => {
  const keep = ({ id }) => (id === 1 ? null : { note: id });
  assert.deepEqual(keepTabs(tabs, tabs[2], keep), { tabs: [{ note: 2 }, { note: 3 }], at: 1 });
  assert.equal(keepTabs(tabs, tabs[0], keep).at, 0);
  assert.equal(
    keepTabs(tabs, tabs[0], () => null),
    null,
  );
  const take = ({ note }) => (Number.isInteger(note) ? { note } : null);
  assert.deepEqual(takeTabs({ tabs: [{ note: 'x' }, null, { note: 3 }], at: 2 }, take), {
    ...{ list: [{ note: 3 }], front: 0 },
  });
  assert.deepEqual(takeTabs({ tabs: [{ note: 'x' }], at: 7 }, take), { list: [], front: 0 });
  assert.equal(takeTabs({ tabs: Array(90).fill({ note: 1 }), at: 80 }, take).list.length, 40);
});

const press = (code, held = '') => ({
  code,
  ctrlKey: held.includes('ctrl'),
  altKey: held.includes('alt'),
  shiftKey: held.includes('shift'),
  metaKey: held.includes('meta'),
});

test('on a PC keyboard Alt and the Windows key are both ⌘', () => {
  assert.equal(keysOf(press('KeyT', 'alt'), false), '⌘T');
  assert.equal(keysOf(press('KeyT', 'meta'), false), '⌘T');
  assert.equal(keysOf(press('KeyL', 'alt meta'), false), '⌥⌘L');
  assert.equal(keysOf(press('KeyF', 'ctrl alt'), false), '⌃⌘F');
  assert.equal(keysOf(press('ArrowUp', 'ctrl'), false), '⌃↑');
});

test('on a Mac the keys keep their own meaning', () => {
  assert.equal(keysOf(press('KeyL', 'alt meta'), true), '⌥⌘L');
  assert.equal(keysOf(press('KeyL', 'alt'), true), null);
});

test('typing is never a shortcut', () => {
  assert.equal(keysOf(press('KeyT'), false), null);
  assert.equal(keysOf(press('KeyT', 'shift'), false), null);
  assert.equal(keysOf(press('F3'), false), 'F3');
});

test('the address field finds sample pages', () => {
  assert.equal(findPage('https://docs.example/start'), 'docs');
  assert.equal(findPage('News'), 'news');
  assert.equal(findPage('constructor'), null);
});
