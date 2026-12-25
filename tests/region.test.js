import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dayOfWeek, monthGrid } from '../shell/src/core/calendar.js';
import { prefs, setPref } from '../shell/src/core/prefs.js';
import {
  appLocales,
  country,
  currency,
  dateShape,
  dateText,
  degrees,
  distanceText,
  firstDay,
  hourText,
  hoursBetween,
  isWeekend,
  moneyText,
  numberText,
  paper,
  secondDate,
  shortDate,
  speedText,
  timeText,
  weekNumber,
} from '../shell/src/core/region.js';
import { cityOf } from '../shell/src/data/zones.js';
import { countries, countryOfZone, currencies, currencyOf } from '../shell/src/data/regions.js';

const evening = new Date(2026, 11, 5, 21, 4, 9);
const live = (region) => setPref('region', region);

test('every country has a name and a currency that exist', () => {
  const known = Intl.supportedValuesOf('currency');
  assert.ok(countries().length > 240);
  for (const [code, name] of countries()) {
    assert.ok(name && name !== code, code);
    assert.ok(known.includes(currencyOf(code)), code);
  }
  assert.equal(new Set(currencies()).size, currencies().length);
});

test('the country comes from the time zone', () => {
  assert.equal(countryOfZone('Africa/Cairo'), 'EG');
  assert.equal(countryOfZone('America/New_York'), 'US');
  assert.equal(countryOfZone('UTC'), null);
});

test('a region brings its own habits', () => {
  live('US');
  assert.equal(country(), 'US');
  assert.deepEqual([firstDay(), currency(), paper()], [0, 'USD', 'Letter']);
  assert.equal(shortDate(evening), '12/05/2026');
  assert.equal(dateText(evening, { month: 'short', day: 'numeric' }), 'Dec 5');
  assert.match(timeText(evening), /^9:04\sPM$/);
  assert.deepEqual([degrees(20), speedText(100), distanceText(10)], [68, '62 mph', '6 miles']);

  live('EG');
  assert.deepEqual([firstDay(), currency(), paper()], [6, 'EGP', 'A4']);
  assert.equal(shortDate(evening), '05/12/2026');
  assert.equal(dateText(evening, { month: 'short', day: 'numeric' }), '5 Dec');
  assert.match(timeText(evening), /^9:04\sPM$/);
  assert.equal(numberText(1234.5), '1,234.5');
  assert.deepEqual([degrees(20), speedText(100)], [20, '100 km/h']);
  assert.ok(isWeekend(new Date(2026, 11, 4)) && !isWeekend(new Date(2026, 11, 6)));

  live('DE');
  assert.equal(timeText(evening), '21:04');
  assert.equal(timeText(evening, { seconds: true }), '21:04:09');
  assert.equal(hourText(evening), '21:04');
  assert.equal(numberText(1234567.8), '1.234.567,8');
  assert.equal(moneyText(4500.5), '€4.500,50');
});

test('a choice is stronger than the region', () => {
  live('US');
  setPref('clockHours', '24');
  setPref('dateOrder', 'ymd');
  setPref('firstDay', '1');
  setPref('temperature', 'c');
  setPref('currency', 'JPY');
  assert.equal(timeText(new Date(2026, 0, 1, 0, 5)), '00:05');
  assert.equal(shortDate(evening), '2026-12-05');
  assert.equal(firstDay(), 1);
  assert.equal(degrees(20), 20);
  assert.equal(moneyText(1200), '¥1,200');
  for (const key of ['clockHours', 'dateOrder', 'firstDay', 'temperature', 'currency'])
    setPref(key, 'auto');
});

test('a second calendar stands beside the first', () => {
  assert.equal(secondDate(evening), '');
  setPref('secondCalendar', 'islamic-umalqura');
  assert.match(secondDate(new Date(2026, 11, 25)), /^16 Rajab 1448/);
  setPref('secondCalendar', 'none');
});

test('weeks begin with the chosen day and have the number of ISO 8601', () => {
  for (const first of [0, 1, 6])
    for (let month = 0; month < 12; month++) {
      const weeks = monthGrid(2026, month, first);
      assert.ok(weeks.every((week) => week.length === 7 && week[0].date.getDay() === first));
      assert.ok(weeks[0].some(({ day, inMonth }) => inMonth && day === 1));
    }
  assert.equal(dayOfWeek(new Date(2026, 11, 5), 6), 0);
  assert.equal(weekNumber(new Date(2026, 0, 1)), 1);
  assert.equal(weekNumber(new Date(2027, 0, 1)), 53);
  assert.equal(weekNumber(new Date(2026, 11, 28)), 53);
});

test('other places are ahead or behind, also by half hours', () => {
  const now = new Date(Date.UTC(2026, 0, 15, 12));
  assert.equal(hoursBetween('Asia/Kolkata', now, 'UTC'), 5.5);
  assert.equal(hoursBetween('America/New_York', now, 'UTC'), -5);
  assert.equal(hoursBetween('UTC', now, 'UTC'), 0);
  assert.equal(cityOf('America/Argentina/Buenos_Aires'), 'Buenos Aires');
  assert.equal(prefs.clocks.length, 0);
});

test('real apps get names that the C library knows', () => {
  setPref('region', 'EG');
  const egypt = appLocales();
  assert.deepEqual(egypt.LANG, ['en_US']);
  assert.deepEqual(egypt.LC_TIME, ['en_AU', 'en_GB']);
  assert.deepEqual(egypt.LC_NUMERIC, ['en_EG', 'ar_EG', 'en_US']);
  assert.deepEqual(
    [egypt.LC_MONETARY[0], egypt.LC_PAPER[0], egypt.clock],
    ['ar_EG', 'en_GB', '12h'],
  );
  setPref('language', 'ar');
  assert.deepEqual(appLocales().LANG, ['ar_EG', 'ar_EG']);
  setPref('language', 'en');
  for (const [code] of countries()) {
    setPref('region', code);
    for (const list of Object.values(appLocales()))
      if (Array.isArray(list))
        assert.ok(
          list.every((name) => /^[a-z]{2,3}_[A-Z]{2}$/.test(name)),
          list,
        );
  }
});

test('the locked screen gets the parts of a date', () => {
  setPref('region', 'EG');
  const options = { weekday: 'short', month: 'short', day: 'numeric' };
  assert.equal(dateShape(options).shape, '{w} {d} {m}');
  setPref('region', 'US');
  const { shape, weekdays, months } = dateShape(options);
  assert.equal(shape, '{w} {m} {d}');
  assert.deepEqual([weekdays[0], weekdays[5], months[11]], ['Sun', 'Fri', 'Dec']);
  setPref('language', 'ar');
  const own = dateShape(options);
  assert.match(own.shape, /^\{w\}.*\{d\}.*\{m\}$/);
  assert.deepEqual([own.weekdays[5], own.months[11]], ['الجمعة', 'ديسمبر']);
  setPref('language', 'en');
  setPref('region', null);
});
