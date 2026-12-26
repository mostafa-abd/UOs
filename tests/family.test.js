import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import {
  KEPT_DAYS,
  addTime,
  isTimeToWarn,
  kinds,
  lastDays,
  lengthText,
  mostUsed,
  sitesIn,
  totalOf,
  usedUp,
} from '../shell/src/data/family.js';

test('time is added to an app of a day, and old days are forgotten', () => {
  let days = addTime({}, '2026-12-25', 'files', 60.4);
  days = addTime(days, '2026-12-25', 'files', 30);
  days = addTime(days, '2026-12-25', 'notes', 10);
  assert.deepEqual(days, { '2026-12-25': { files: 90, notes: 10 } });
  assert.equal(totalOf(days['2026-12-25']), 100);
  assert.equal(totalOf(undefined), 0);
  assert.equal(addTime(days, '2026-12-25', 'files', 0), days);
  // Nobody looks at one window for a whole night.
  assert.equal(addTime({}, '2026-12-25', 'files', 40_000)['2026-12-25'].files, 7200);
  for (let day = 1; day <= 31; day++)
    days = addTime(days, `2027-01-${String(day).padStart(2, '0')}`, 'files', 5);
  assert.equal(Object.keys(days).length, KEPT_DAYS);
  assert.ok(!('2026-12-25' in days));
});

test('today is counted, also after the clock went back', () => {
  let days = {};
  for (let day = 1; day <= 28; day++)
    days = addTime(days, `2027-03-${String(day).padStart(2, '0')}`, 'files', 5);
  days = addTime(addTime(days, '2027-01-01', 'files', 60), '2027-01-01', 'files', 60);
  assert.deepEqual([Object.keys(days).length, days['2027-01-01'].files], [KEPT_DAYS, 120]);
});

test('a week ends today', () => {
  const days = lastDays(new Date(2026, 0, 2));
  assert.deepEqual([days.length, days[0], days.at(-1)], [7, '2025-12-27', '2026-01-02']);
  assert.deepEqual(mostUsed([{ a: 1, b: 5 }, undefined, { a: 7 }]), [
    ['a', 8],
    ['b', 5],
  ]);
  assert.deepEqual([0, 59.6, 90, 120].map(lengthText), ['0 min', '1 h', '1 h 30 min', '2 h']);
});

test('sites are taken from what people paste', () => {
  const { good, bad } = sitesIn('https://www.Example.com/page?a=1\nkids.example.org, example.com');
  assert.deepEqual([good, bad], [['example.com', 'kids.example.org'], []]);
  assert.deepEqual(sitesIn('nonsense http://'), { good: [], bad: ['nonsense', 'http://'] });
});

test('somebody with limits hears it 10, 5 and 1 minutes before the end, each time once', () => {
  let before = null;
  const heard = [];
  for (let left = 14; left >= 0; left--) {
    if (isTimeToWarn(left, before)) heard.push(left);
    before = left;
  }
  assert.deepEqual(heard, [10, 5, 1]);
  assert.ok(isTimeToWarn(3, null) && !isTimeToWarn(null, 3) && !isTimeToWarn(0, 1));
});

test('an app whose time ends is told once, and on the next day again', () => {
  const warned = new Set();
  const day = (used) => usedUp({ files: { limit: 30, used }, mail: { used: 90 } }, warned);
  assert.deepEqual([day(29), day(30), day(31)], [[], ['files'], []]);
  // The desktop runs on, and the next day begins.
  assert.deepEqual([usedUp({}, warned), day(30)], [[], ['files']]);
  assert.deepEqual([day(2), day(30)], [[], ['files']]);
});

test('the page and the keeper know the same kinds of apps', async () => {
  const text = await readFile('system/src/bin/universal-os-keeper/family.rs', 'utf8');
  const [, list] = text.match(/const KINDS: .*? = \[(.*?)\];/);
  assert.deepEqual(JSON.parse(`[${list}]`).sort(), Object.keys(kinds).sort());
});
