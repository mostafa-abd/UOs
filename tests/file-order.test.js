import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import {
  carryLooks,
  columnTracks,
  dateGroup,
  groupFiles,
  lookOf,
  moveColumn,
  sayDate,
  sortFiles,
  toggleColumn,
  withLook,
} from '../shell/src/data/file-order.js';

// The country decides how dates and numbers are written.
prefs.region = 'EG';

const at = (text) => new Date(text);
const now = at('2026-12-25T15:00:00');
const file = (name, more) => ({ name, kind: 'file', ...more });
const list = [
  file('Bill 10.pdf', { bytes: 500, modified: at('2026-12-25T09:05:00'), tag: 'red' }),
  file('bill 9.pdf', { bytes: 2_000_000, modified: at('2026-12-24T23:50:00') }),
  { name: 'Work', kind: 'folder', modified: at('2026-11-30T10:00:00') },
  file('Äpfel.txt', { bytes: 150_000, modified: at('2024-05-01T10:00:00'), tag: 'green' }),
];
const about = {
  kindOf: ({ kind, name }) => (kind === 'folder' ? 'Folder' : name.split('.')[1]),
  openedOf: ({ name }) => (name === 'Work' ? 5 : null),
  sizeOf: ({ bytes }) => bytes ?? null,
  tagOf: ({ tag }) => tag ?? '',
  tagPlace: ({ tag }) => (tag ? ['red', 'green'].indexOf(tag) : null),
};
const names = (items) => items.map(({ name }) => name);
const sorted = (look) => names(sortFiles(list, look, about));

test('names are sorted as people count, with or without folders first', () => {
  const plain = ['Äpfel.txt', 'bill 9.pdf', 'Bill 10.pdf', 'Work'];
  assert.deepEqual(sorted({ sort: 'name' }), plain);
  assert.deepEqual(sorted({ sort: 'name', down: true }), [...plain].reverse());
  assert.deepEqual(sorted({ sort: 'name', foldersFirst: true })[0], 'Work');
  assert.deepEqual(sorted({ sort: 'none' }), names(list));
});

test('the newest and the largest come first, and what has no value comes last both ways', () => {
  assert.deepEqual(sorted({ sort: 'modified' }), [
    'Bill 10.pdf',
    'bill 9.pdf',
    'Work',
    'Äpfel.txt',
  ]);
  assert.deepEqual(sorted({ sort: 'size' }), ['bill 9.pdf', 'Äpfel.txt', 'Bill 10.pdf', 'Work']);
  assert.equal(sorted({ sort: 'size', down: false }).at(-1), 'Work');
  assert.equal(sorted({ sort: 'opened' })[0], 'Work');
  assert.deepEqual(sorted({ sort: 'tag' }).slice(0, 2), ['Bill 10.pdf', 'Äpfel.txt']);
});

test('groups follow their own order, and the files in them the order of the view', () => {
  const titles = (by) => groupFiles(sortFiles(list, {}, about), by, about, now);
  assert.deepEqual(
    titles('modified').map(({ title }) => title),
    ['Today', 'Yesterday', 'Previous 30 Days', '2024'],
  );
  assert.deepEqual(
    titles('kind').map(({ title, items }) => [title, names(items)]),
    [
      ['Folders', ['Work']],
      ['pdfs', ['bill 9.pdf', 'Bill 10.pdf']],
      ['txts', ['Äpfel.txt']],
    ],
  );
  assert.deepEqual(
    titles('size').map(({ title }) => title),
    ['1 MB to 100 MB', '100 KB to 1 MB', 'Under 100 KB', 'Folders'],
  );
  assert.deepEqual(
    titles('name').map(({ title }) => title),
    ['A', 'B', 'W'],
  );
  assert.equal(titles('tag').at(-1).title, 'No Tags');
  assert.equal(groupFiles(list, 'none', about).length, 1);
});

test('dates are said as people say them', () => {
  assert.equal(sayDate(at('2026-12-25T09:05:00'), now), 'Today, 9:05 AM');
  assert.equal(sayDate(at('2026-12-24T23:50:00'), now), 'Yesterday, 11:50 PM');
  assert.equal(sayDate(at('2026-12-24T23:50:00'), now, false), '24 Dec 2026, 11:50 PM');
  assert.equal(sayDate(null, now), '--');
  assert.equal(dateGroup(at('2026-12-19T09:00:00'), now), 'Previous 7 Days');
  assert.equal(dateGroup(at('2026-03-02T09:00:00'), now), 'March');
  assert.equal(dateGroup(at('2027-01-02T09:00:00'), now), 'Later');
});

test('columns can be chosen, moved and made wider', () => {
  assert.deepEqual(toggleColumn(['modified', 'kind'], 'size'), ['modified', 'size', 'kind']);
  assert.deepEqual(toggleColumn(['modified', 'kind'], 'kind'), ['modified']);
  assert.deepEqual(moveColumn(['modified', 'size', 'kind'], 'kind', 'modified'), [
    'kind',
    'modified',
    'size',
  ]);
  assert.deepEqual(moveColumn(['modified', 'size'], 'modified', null), ['size', 'modified']);
  assert.equal(columnTracks(['size'], { size: 5 }), 'minmax(150px, 1fr) 48px');
  assert.equal(columnTracks([], { name: 300 }), '300px');
});

test('a folder keeps its look, also under a new name', () => {
  let looks = withLook({}, 'Documents', { view: 'list' });
  looks = withLook(looks, 'Documents', { sort: 'size' });
  looks = withLook(looks, 'Documents/Work', { group: 'kind' });
  assert.deepEqual(lookOf(looks, 'Documents').sort, 'size');
  assert.equal(lookOf(looks, 'Documents', { sort: 'kind', gap: 10 }).gap, 10);
  assert.equal(lookOf(looks, 'Music', { view: 'gallery' }).view, 'gallery');
  const moved = carryLooks(looks, 'Documents', 'Papers');
  assert.deepEqual(Object.keys(moved), ['Papers', 'Papers/Work']);
  assert.equal(carryLooks(looks, 'Doc', 'X'), looks);
  let many = {};
  for (let i = 0; i < 405; i++) many = withLook(many, `f${i}`, { view: 'list' });
  assert.equal(Object.keys(many).length, 400);
  assert.ok(!many.f0 && many.f404);
});
