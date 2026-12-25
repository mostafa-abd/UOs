import assert from 'node:assert/strict';
import test from 'node:test';
import { cssName, cssWeight, fontsIn, isFontFile, ownFiles } from '../shell/src/data/fonts.js';

const list = [
  { family: 'Amiri', mono: false, styles: [{ own: 'a.ttf' }, { own: 'a.ttf' }, { own: 'b.ttf' }] },
  { family: 'DejaVu Sans Mono', mono: true, styles: [{}] },
  { family: 'Noto Sans', mono: false, styles: [{}, {}] },
];

test('fonts are found by group and name', () => {
  const names = (...how) => fontsIn(list, ...how).map(({ family }) => family);
  assert.deepEqual(names('own'), ['Amiri']);
  assert.deepEqual(names('mono'), ['DejaVu Sans Mono']);
  assert.deepEqual(names('all', ' sans'), ['DejaVu Sans Mono', 'Noto Sans']);
  assert.deepEqual(ownFiles(list[0]), ['a.ttf', 'b.ttf']);
  assert.ok(isFontFile('Amiri.TTF') && !isFontFile('ttf.txt'));
});

test('thickness and names are ready for a web page', () => {
  assert.deepEqual(
    [0, 80, 100, 180, 200, 210, 999].map(cssWeight),
    [100, 400, 500, 600, 700, 900, 900],
  );
  assert.equal(cssWeight(90), 450);
  assert.equal(cssName('Noto Sans'), '"Noto Sans"');
  assert.equal(cssName('a"b\\'), '"a\\22 b\\5c "');
});
