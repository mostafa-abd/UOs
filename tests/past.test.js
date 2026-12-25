import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import { byDay, dayOf, hasPast, noteOf, folderOf } from '../shell/src/data/past.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

const now = new Date(2026, 11, 25, 9, 30).getTime();
const at = (...parts) => new Date(...parts).getTime() / 1000;

test('times are said as people say them', () => {
  assert.equal(dayOf(at(2026, 11, 25, 0, 5), now), 'Today');
  assert.equal(dayOf(at(2026, 11, 24, 23, 55), now), 'Yesterday');
  assert.equal(dayOf(at(2026, 11, 21, 12), now), 'Monday, December 21');
  assert.deepEqual(
    byDay([at(2026, 11, 25, 9), at(2026, 11, 25, 8), at(2026, 11, 24, 14, 5)], now).map(
      ({ day, times }) => [day, ...times.map(({ text }) => text)],
    ),
    [
      ['Today', '9:00 AM', '8:00 AM'],
      ['Yesterday', '2:05 PM'],
    ],
  );
  assert.deepEqual(byDay([], now), []);
});

test('the note fits into the name of a file on every system', () => {
  assert.equal(noteOf(at(2026, 11, 24, 14, 5)), 'Dec 24, 14.05');
});

test('only files of the home folder that can be seen have earlier versions', () => {
  assert.ok(hasPast('Documents/Plan.txt') && hasPast(''));
  assert.ok(
    !hasPast('/disk:3/Plan.txt') && !hasPast('.config/x') && !hasPast('a/.b') && !hasPast(null),
  );
  assert.equal(folderOf('Documents/a/Plan.txt'), 'Documents/a');
  assert.equal(folderOf('Plan.txt'), '');
});
