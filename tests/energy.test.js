import assert from 'node:assert/strict';
import { test } from 'node:test';
import { defaults } from '../shell/src/core/prefs.js';
import { chartOf, idleTimes, noteCharge, timeText, warningOf } from '../shell/src/data/energy.js';

test('the times go to the computer in seconds, once for power and once for the battery', () => {
  assert.deepEqual(idleTimes(defaults), [
    { off: 600, lock: 300, saver: 0, sleep: 0 },
    { off: 300, lock: 300, saver: 0, sleep: 1800 },
  ]);
  const own = { screenOff: '0', screenOffBattery: '2', lockAfter: 'never' };
  assert.deepEqual(idleTimes({ ...own, sleepAfter: '60', sleepBattery: '0' }), [
    { off: 0, lock: null, saver: 0, sleep: 3600 },
    { off: 120, lock: null, saver: 0, sleep: 0 },
  ]);
  assert.equal(idleTimes({ ...defaults, saverAfter: 5 })[1].saver, 300);
  assert.deepEqual(idleTimes({ ...defaults, saverAfter: 5, keepAwake: true }), [{}, {}]);
});

test('each warning about the battery comes once', () => {
  const at = (charge, state = 'Discharging') => ({ charge, state });
  assert.equal(warningOf(at(21), at(20)), 20);
  assert.equal(warningOf(at(20), at(19)), null);
  assert.equal(warningOf(at(19), at(9)), 10);
  assert.equal(warningOf(at(6), at(5)), 5);
  assert.equal(warningOf(at(4), at(3)), 'last');
  assert.equal(warningOf(at(3), at(2)), null);
  assert.equal(warningOf(null, at(8)), 10);
  assert.equal(warningOf(at(8, 'Charging'), at(8)), 10);
  assert.equal(warningOf(at(21), at(20, 'Charging')), null);
});

test('the last day of the battery is kept small', () => {
  const hour = 3600_000;
  let log = [];
  log = noteCharge(log, { charge: 80, state: 'Discharging' }, 100 * hour);
  assert.equal(noteCharge(log, { charge: 80, state: 'Discharging' }, 100.5 * hour), log);
  log = noteCharge(log, { charge: 79, state: 'Discharging' }, 100.5 * hour);
  log = noteCharge(log, { charge: 79, state: 'Charging' }, 101 * hour);
  assert.equal(log.length, 3);
  const bars = chartOf(log, 101 * hour);
  assert.equal(bars.length, 48);
  assert.deepEqual(bars.at(-1), { charge: 79, plugged: true });
  assert.equal(bars[0], null);
  assert.equal(noteCharge(log, { charge: 5, state: 'Charging' }, 200 * hour).length, 1);
});

test('times are said in words', () => {
  assert.equal(timeText(200), '3 hours 20 minutes');
  assert.equal(timeText(61), '1 hour 1 minute');
  assert.equal(timeText(0), '0 minutes');
});
