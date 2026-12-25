import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isSameDay, monthGrid } from '../shell/src/core/calendar.js';
import { prefs } from '../shell/src/core/prefs.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

test('a month grid is made of full weeks that start on Sunday', () => {
  for (let month = 0; month < 12; month++) {
    const weeks = monthGrid(2026, month);
    assert.ok(weeks.every((week) => week.length === 7 && week[0].date.getDay() === 0));
    const days = weeks.flat().filter((cell) => cell.inMonth);
    assert.equal(days.length, new Date(2026, month + 1, 0).getDate());
  }
});

test('leap years have 29 days in February', () => {
  assert.equal(
    monthGrid(2028, 1)
      .flat()
      .filter((cell) => cell.inMonth).length,
    29,
  );
});

test('isSameDay ignores the time', () => {
  assert.ok(isSameDay(new Date(2026, 0, 1, 1), new Date(2026, 0, 1, 23)));
  assert.ok(!isSameDay(new Date(2026, 0, 1), new Date(2026, 0, 2)));
});
