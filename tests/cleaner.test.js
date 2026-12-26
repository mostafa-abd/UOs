import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  bytesOf,
  heaviest,
  orderOf,
  partsOf,
  sampleParts,
  sizeOf,
  whatWasFreed,
} from '../shell/src/data/cleaner.js';

test('the sum of a removal follows what was chosen', () => {
  const weight = { app: 100, data: 20, parts: 3, support: 4000 };
  assert.equal(bytesOf({ weight, data: true, support: true }), 4123);
  assert.equal(bytesOf({ weight, data: false, support: false }), 103);
  assert.equal(bytesOf({ weight: { app: null, data: null }, data: true, support: true }), 0);
  assert.equal(bytesOf({ weight: null, data: true }), 0);
});

test('after a removal it says what is left', () => {
  assert.equal(whatWasFreed({ freed: 1.2e9 }, false), '1.2 GB has been freed.');
  assert.equal(whatWasFreed({}, false), 'All of its data has been deleted.');
  assert.match(whatWasFreed({ freed: 1.2e9 }, true), /Cleaner can delete it/);
  assert.equal(
    whatWasFreed({ freed: 1e6, kept: 'Documents/Editor' }, true),
    '1.0 MB has been freed. Its documents are now in Documents/Editor.',
  );
  // A Windows program without documents had nothing to keep.
  assert.equal(whatWasFreed({ freed: 1e6, kept: null }, true), '1.0 MB has been freed.');
  assert.match(whatWasFreed({ freed: 0, later: true }, false), /Brave is closed/);
  assert.equal(whatWasFreed({ freed: 5, problem: 'Wine stayed' }, false), 'Wine stayed');
});

test('only what comes back by itself is chosen from the beginning', () => {
  const parts = partsOf(sampleParts);
  assert.deepEqual(
    parts.map(({ key, safe }) => [key, Boolean(safe)]),
    [
      ['cache', true],
      ['parts', true],
      ['left:org.inkscape.Inkscape', false],
      ['trash', false],
    ],
  );
  assert.equal(parts[2].name, 'Data of Inkscape');
  assert.equal(sizeOf(parts, new Set(['cache', 'trash'])), sampleParts.cache + sampleParts.trash);
  assert.deepEqual(orderOf(new Set(['trash', 'left:org.a.B'])), {
    cache: false,
    parts: false,
    trash: true,
    left: ['org.a.B'],
  });
  assert.deepEqual(partsOf({ cache: 0, parts: 0, left: [], trash: 0 }), []);
});

test('the apps that use the most memory come first, and the desktop is not one of them', () => {
  const one = (group, memory) => ({ group, memory, cpu: 1, key: group });
  const list = heaviest([
    one('desktop', 9e8),
    one('system', 9e8),
    one('other', 9e8),
    one('flatpak:org.a.Small', 1e6),
    one('browser', 1e8),
    one('flatpak:org.a.Large', 3e8),
    one('browser', 1e8),
  ]);
  assert.deepEqual(
    list.map(({ group, memory }) => [group, memory]),
    [
      ['flatpak:org.a.Large', 3e8],
      ['browser', 2e8],
    ],
  );
});
