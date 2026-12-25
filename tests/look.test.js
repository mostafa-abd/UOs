import assert from 'node:assert/strict';
import test from 'node:test';
import {
  isBetween,
  isDarkTime,
  isDue,
  isPicture,
  nextOf,
  sunTimes,
} from '../shell/src/data/look.js';

const near = (time, text) => Math.abs(time - new Date(text)) < 4 * 60_000;
const cairo = { lat: 30.04, lon: 31.24 };

test('the sun rises and sets where the city is', () => {
  const winter = sunTimes(new Date(2026, 11, 25), cairo);
  assert.ok(near(winter.rise, '2026-12-25T04:47:00Z'), String(winter.rise));
  assert.ok(near(winter.set, '2026-12-25T15:01:00Z'), String(winter.set));
  const summer = sunTimes(new Date(2026, 5, 21), { lat: 51.51, lon: -0.13 });
  assert.ok(near(summer.rise, '2026-06-21T03:43:00Z'), String(summer.rise));
  assert.ok(near(summer.set, '2026-06-21T20:22:00Z'), String(summer.set));
  // Tromsø has no night in June and no day in December.
  const north = { lat: 69.65, lon: 18.96 };
  assert.equal(sunTimes(new Date(2026, 5, 21), north).never, 'up');
  assert.equal(sunTimes(new Date(2026, 11, 21), north).never, 'down');
});

test('dark comes in the evening, with the sun, or at own times', () => {
  const at = (hour, minute = 0) => new Date(2026, 11, 25, hour, minute);
  const evening = { when: 'evening' };
  assert.deepEqual(
    [5, 6, 18, 19].map((hour) => isDarkTime(evening, at(hour))),
    [true, false, false, true],
  );
  // Without a city there is no sunset.
  assert.equal(isDarkTime({ when: 'sun' }, at(19)), true);
  assert.equal(isDarkTime({ when: 'sun', place: cairo }, new Date('2026-12-25T15:30:00Z')), true);
  assert.equal(isDarkTime({ when: 'sun', place: cairo }, new Date('2026-12-25T14:30:00Z')), false);
  const own = { when: 'own', from: '20:30', to: '07:15' };
  assert.deepEqual(
    [isDarkTime(own, at(20, 29)), isDarkTime(own, at(20, 30)), isDarkTime(own, at(7, 14))],
    [false, true, true],
  );
  assert.equal(isBetween('09:00', '17:00', at(17)), false);
});

test('wallpapers change when it is time', () => {
  assert.equal(isDue('0', 0), false);
  assert.equal(isDue('5', 0, 5 * 60_000), true);
  assert.equal(isDue('5', 60_000, 5 * 60_000), false);
  assert.equal(isDue('5', 9e15, 5 * 60_000), true, 'the clock was wrong before');
  assert.equal(
    nextOf(['a', 'b'], 'a', () => 0.99),
    'b',
  );
  assert.equal(nextOf(['a'], 'a'), null);
  assert.ok(isPicture('Sea.JPG') && !isPicture('notes.txt'));
});
