import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  everyDay,
  isTime,
  openingOf,
  startsAlone,
  toggleStart,
} from '../shell/src/data/startup.js';

test('an app is added once, and then only turned on and off', () => {
  const one = toggleStart([], 'mail');
  assert.deepEqual(one, [{ id: 'mail', delay: 0, on: true }]);
  const off = toggleStart([{ ...one[0], delay: 30 }], 'mail');
  assert.deepEqual(off, [{ id: 'mail', delay: 30, on: false }]);
  assert.equal(startsAlone(off, 'mail'), false);
  assert.equal(toggleStart(off, 'mail', true).length, 1);
});

test('the chosen apps open first, then those of last time, and never one that is gone', () => {
  const prefs = {
    startApps: [
      { id: 'mail', delay: 30, on: true },
      { id: 'notes', delay: 0, on: false },
      { id: 'gone', delay: 0, on: true },
    ],
    reopenApps: true,
    lastApps: ['notes', 'mail', 'files', 'gone-too'],
  };
  const exists = (id) => !id.startsWith('gone');
  assert.deepEqual(openingOf(prefs, exists), [
    { id: 'mail', delay: 30 },
    { id: 'files', delay: 0 },
  ]);
  assert.deepEqual(openingOf({ ...prefs, reopenApps: false }, exists), [{ id: 'mail', delay: 30 }]);
});

test('the day ends one minute after the question, on the chosen days', () => {
  const at = new Date(2026, 11, 25, 23, 29, 10);
  const plan = { what: 'off', time: '23:30', days: everyDay, on: true };
  assert.equal(isTime(plan, at), true);
  assert.equal(isTime({ ...plan, on: false }, at), false);
  assert.equal(isTime({ ...plan, days: [at.getDay() + 1] }, at), false);
  assert.equal(isTime(plan, new Date(2026, 11, 25, 23, 28)), false);
  // Just after midnight belongs to the next day.
  const late = { ...plan, time: '00:00', days: [(at.getDay() + 1) % 7] };
  assert.equal(isTime(late, new Date(2026, 11, 25, 23, 59, 5)), true);
  assert.equal(isTime(null, at), false);
});
