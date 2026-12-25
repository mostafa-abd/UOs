import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  dayKey,
  dueAt,
  eventsOn,
  fromClock,
  layOut,
  shortDay,
  timeName,
  toClock,
} from '../shell/src/core/events.js';
import { prefs } from '../shell/src/core/prefs.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

const event = (change) => ({
  id: 1,
  title: 'A',
  date: '2026-01-31',
  start: 600,
  end: 660,
  repeat: 'never',
  ...change,
});
const happens = (change, ...day) => eventsOn([event(change)], new Date(...day)).length === 1;

test('an event is on its own day only', () => {
  assert.ok(happens({}, 2026, 0, 31, 23, 59));
  assert.ok(!happens({}, 2026, 1, 1));
  assert.ok(!happens({ repeat: 'daily' }, 2026, 0, 30));
});

test('events repeat', () => {
  assert.ok(happens({ repeat: 'daily' }, 2026, 1, 1));
  assert.ok(happens({ repeat: 'weekly' }, 2026, 1, 7));
  assert.ok(!happens({ repeat: 'weekly' }, 2026, 1, 8));
  assert.ok(happens({ repeat: 'monthly' }, 2026, 2, 31));
  assert.ok(!happens({ repeat: 'monthly' }, 2026, 1, 28));
  assert.ok(happens({ repeat: 'yearly' }, 2027, 0, 31));
});

test('times are written and read', () => {
  assert.equal(toClock(fromClock('09:05')), '09:05');
  assert.equal(timeName(0), '12 AM');
  assert.equal(timeName(750), '12:30 PM');
  assert.equal(dayKey(new Date(2026, 0, 5, 23)), '2026-01-05');
});

test('an event is announced before it begins, also over midnight', () => {
  const early = event({ date: '2026-02-01', start: 5 });
  assert.equal(dueAt([early], new Date(2026, 0, 31, 23, 55), 10).length, 1);
  assert.equal(dueAt([early], new Date(2026, 0, 31, 23, 56), 10).length, 0);
});

test('events that overlap share the width', () => {
  const list = layOut([
    event({ id: 1, start: 0, end: 120 }),
    event({ id: 2, start: 60, end: 90 }),
    event({ id: 3, start: 90, end: 150 }),
    event({ id: 4, start: 150, end: 200 }),
  ]);
  assert.deepEqual(
    list.map(({ event, column, columns }) => [event.id, column, columns]),
    [
      [1, 0, 2],
      [2, 1, 2],
      [3, 1, 2],
      [4, 0, 1],
    ],
  );
});

test('a short list of the day lets go of what is over first', () => {
  const day = [60, 120, 180, 240].map((start) => ({ start, end: start + 30 }));
  assert.deepEqual(shortDay(day, 200, 4), { shown: day, left: 0 });
  assert.deepEqual(shortDay(day, 200, 3), { shown: [day[2], day[3]], left: 0 });
  assert.deepEqual(shortDay(day, 0, 3), { shown: day.slice(0, 3), left: 1 });
  const whole = { start: 0, end: 0, allDay: true };
  assert.deepEqual(shortDay([whole, ...day], 1400, 2).shown, [whole]);
});
