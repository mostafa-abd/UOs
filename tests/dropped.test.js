import assert from 'node:assert/strict';
import { test } from 'node:test';
import { appZoneAt } from '../shell/src/apps/drop-apps.js';
import { goodName, sortDropped } from '../shell/src/data/dropped.js';

/** An element of the page that lies in the place with this selector. */
const under = (own) => ({ closest: (selector) => (selector === own ? { own } : null) });

test('a dropped thing gets a name that every disk can hold', () => {
  assert.equal(goodName('photo.png'), 'photo.png');
  assert.equal(goodName('../../etc/passwd'), '-..-etc-passwd');
  assert.equal(goodName('.bashrc'), 'bashrc');
  assert.equal(goodName('a:b?.jpg'), 'a-b-.jpg');
  assert.equal(goodName('a\nb'), 'a-b');
  assert.equal(goodName(''), 'File');
  assert.equal(goodName('...'), 'File');
  assert.equal(goodName('صورة.jpg'), 'صورة.jpg');
});

test('what was dropped is sorted by where it is', () => {
  const files = ['a', 'b', 'c', 'd'].map((name) => ({ name }));
  const places = [
    { path: 'Documents/a', outside: false },
    { path: null, outside: true },
    { path: null, outside: false },
  ];
  const { known, outside, loose } = sortDropped(files, places);
  assert.deepEqual(known, ['Documents/a']);
  assert.deepEqual(outside, [{ file: files[1], at: 1 }]);
  // Also one that the bridge said nothing about.
  assert.deepEqual(loose, [
    { file: files[2], at: 2 },
    { file: files[3], at: 3 },
  ]);
});

test('only windows that can use the files take them', () => {
  const text = { path: 'a.txt', name: 'a.txt', kind: 'text', bytes: 5 };
  const picture = { path: 'a.png', name: 'a.png', kind: 'picture', bytes: 5 };
  const folder = { path: 'Work', name: 'Work', kind: 'folder', bytes: 0 };
  assert.equal(appZoneAt(under('#scene')), null);
  assert.equal(appZoneAt(null), null);
  const letter = appZoneAt(under('[data-of="mail"] .compose'));
  assert.equal(letter.fits([text, picture]), true);
  assert.equal(letter.fits([folder]), false);
  const editor = appZoneAt(under('[data-of="editor"] .body'));
  assert.equal(editor.fits([text]), true);
  assert.equal(editor.fits([text, picture]), false);
  assert.equal(editor.fits(Array(11).fill(text)), false);
});
