import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  again,
  clockCities,
  daysText,
  due,
  findCities,
  leftText,
  lengthText,
  nearer,
  nextMoment,
  nextRing,
  timeIn,
  turned,
  untilText,
  watchText,
} from '../shell/src/data/alarms.js';
import { allZones } from '../shell/src/data/zones.js';

const at = (...parts) => new Date(...parts).getTime();
/** Friday, 25 December 2026, 9:00. */
const now = at(2026, 11, 25, 9);
const MINUTE = 60_000;

test('an alarm rings at the next such time on one of its days', () => {
  assert.equal(nextRing({ time: '09:30' }, now), at(2026, 11, 25, 9, 30));
  assert.equal(nextRing({ time: '09:00' }, now), at(2026, 11, 26, 9));
  assert.equal(nextRing({ time: '07:15', days: [1, 2] }, now), at(2026, 11, 28, 7, 15));
  assert.equal(nextRing({ time: '08:00', days: [5] }, now), at(2027, 0, 1, 8));
  assert.equal(nextRing({ time: '10:00', days: [5] }, now), at(2026, 11, 25, 10));
});

test('what is due rings once, and only an alarm with days stays on', () => {
  const once = turned({ id: 1, time: '09:10', days: [] }, true, now);
  const daily = turned({ id: 2, time: '09:10', days: [0, 1, 2, 3, 4, 5, 6] }, true, now);
  const timer = { id: 3, seconds: 60, ends: now + MINUTE };
  const paused = { id: 4, seconds: 60, left: 1000 };
  assert.equal(nextMoment([once, daily], [timer, paused]), now + MINUTE);
  assert.deepEqual(due([once], [timer], now).rings, []);

  const later = due([once, daily], [timer, paused], now + 10 * MINUTE);
  assert.deepEqual(
    later.rings.map(({ kind, thing }) => [kind, thing.id]),
    [
      ['alarm', 1],
      ['alarm', 2],
      ['timer', 3],
    ],
  );
  assert.deepEqual([later.alarms[0].on, later.alarms[1].on], [false, true]);
  assert.equal(later.alarms[1].next, at(2026, 11, 26, 9, 10));
  assert.deepEqual(later.timers, [paused]);
  assert.equal(due(later.alarms, later.timers, now + 11 * MINUTE).rings.length, 0);
});

test('an alarm that was missed long ago is told, and does not ring', () => {
  const alarm = turned({ id: 1, time: '09:10', days: [] }, true, now);
  const { rings, missed } = due([alarm], [], now + 300 * MINUTE);
  assert.deepEqual([rings.length, missed.length], [0, 1]);
});

test('a snoozed alarm rings again, and keeps its usual time', () => {
  const daily = turned({ id: 2, time: '09:10', days: [5, 6] }, true, now);
  const { alarms } = due([daily], [], now + 10 * MINUTE);
  const snoozed = { ...alarms[0], snooze: now + 19 * MINUTE };
  assert.equal(nextMoment([snoozed], []), now + 19 * MINUTE);
  const after = due([snoozed], [], now + 19 * MINUTE);
  assert.equal(after.rings.length, 1);
  assert.equal(after.alarms[0].next, at(2026, 11, 26, 9, 10));
  // Turning it off ends the snooze too.
  assert.equal(nextMoment([turned(snoozed, false, now)], []), null);
});

test('after a journey the alarm rings at the time of the new place', () => {
  const alarm = { id: 1, time: '09:10', days: [], on: true, next: now + 999 * MINUTE };
  assert.equal(again([alarm], now)[0].next, at(2026, 11, 25, 9, 10));
});

test('times are written the way people read them', () => {
  assert.equal(daysText([5, 1, 2, 3, 4]), 'Weekdays');
  assert.equal(daysText([6, 0]), 'Weekends');
  assert.equal(daysText([3]), 'Every Wednesday');
  assert.equal(daysText([3, 1]), 'Mon, Wed');
  assert.equal(untilText(now + 440 * MINUTE, now), 'in 7 h 20 min');
  assert.equal(untilText(now + 1500 * MINUTE, now), 'in 1 day 1 h');
  assert.equal(leftText(299_001), '5:00');
  assert.equal(leftText(3_900_000), '1:05:00');
  assert.equal(watchText(67_428), '1:07.42');
  assert.deepEqual([300, 7200, 90].map(lengthText), ['5 min', '2 h', '1:30']);
});

test('cities are found by any part of their name, and have a time', () => {
  const cities = clockCities(allZones());
  assert.ok(cities.length > 350);
  assert.equal(findCities(cities, 'caio')[0], undefined);
  assert.equal(findCities(cities, 'cairo')[0].zone, 'Africa/Cairo');
  assert.equal(findCities(cities, 'new y')[0].zone, 'America/New_York');
  assert.equal(findCities(cities, 'mecca')[0].zone, 'Asia/Riyadh');
  for (const { zone } of cities) assert.ok(timeIn(zone).difference, zone);
  const kolkata = timeIn('Asia/Kolkata', new Date(Date.UTC(2026, 11, 25, 20, 0)));
  assert.deepEqual([kolkata.hour, kolkata.minute, kolkata.day], [1, 30, 'Tomorrow']);
});

test('after the clock was ahead, alarms and timers ring at their time again', () => {
  const days = [0, 1, 2, 3, 4, 5, 6];
  const ahead = now + 3 * 60 * MINUTE;
  // Turned on while the clock said 12:00, so 10:00 seemed to be tomorrow.
  const daily = turned({ id: 1, time: '10:00', days }, true, ahead);
  const snoozed = { ...daily, id: 2, snooze: ahead + 9 * MINUTE };
  const timer = { id: 3, seconds: 300, ends: ahead + 5 * MINUTE };
  assert.equal(daily.next, at(2026, 11, 26, 10));
  const { alarms, timers } = nearer([daily, snoozed], [timer], now);
  assert.equal(alarms[0].next, at(2026, 11, 25, 10));
  assert.equal(alarms[1].snooze, now + 9 * MINUTE);
  assert.equal(timers[0].ends, now + 5 * MINUTE);
});

test('a clock that goes back a little lets nothing ring twice', () => {
  const daily = turned({ id: 1, time: '09:00', days: [0, 1, 2, 3, 4, 5, 6] }, true, now);
  const off = turned({ id: 2, time: '12:00' }, false, now);
  const [alarms, timers] = [
    [daily, off],
    [
      { id: 3, seconds: 300, ends: now + 5 * MINUTE },
      { id: 4, seconds: 300, left: 1000 },
    ],
  ];
  const same = nearer(alarms, timers, now);
  assert.ok(same.alarms === alarms && same.timers === timers);
  assert.equal(nearer(alarms, [], now - 5000).alarms, alarms);
});
