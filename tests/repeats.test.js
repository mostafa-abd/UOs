import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  daysBetween,
  keyOfDay,
  LAST_DAY,
  numberOfDay,
  partsOf,
  readRule,
  repeatFrom,
  ruleText,
  timesBefore,
} from '../shell/src/core/repeats.js';

const days = (event, from, to) =>
  daysBetween({ date: '2026-01-05', ...event }, numberOfDay(from), numberOfDay(to)).map(keyOfDay);
/** The first days of a rule as it stands in a file. */
const first = (rule, date, count = 5, to = '2040-01-01') =>
  days({ date, ...repeatFrom(rule, date) }, date, to).slice(0, count);

test('days are numbers and back', () => {
  for (const key of ['1950-02-28', '1970-01-01', '2026-12-31', '2028-02-29'])
    assert.equal(keyOfDay(numberOfDay(key)), key);
});

test('every two weeks, on chosen days', () => {
  assert.deepEqual(days({ repeat: 'weekly', every: 2, days: [1, 3] }, '2026-01-01', '2026-02-05'), [
    '2026-01-05',
    '2026-01-07',
    '2026-01-19',
    '2026-01-21',
    '2026-02-02',
    '2026-02-04',
  ]);
  // From far away the same weeks are counted.
  assert.deepEqual(days({ repeat: 'weekly', every: 2 }, '2036-01-01', '2036-01-20'), [
    '2036-01-07',
  ]);
});

test('a row ends on a day or after a number of times', () => {
  const daily = { repeat: 'daily' };
  assert.equal(days({ ...daily, until: '2026-01-10' }, '2026-01-01', '2027-01-01').length, 6);
  assert.equal(days({ ...daily, count: 3 }, '2026-01-07', '2027-01-01').length, 1);
  // What was left out counts too.
  assert.deepEqual(
    days({ ...daily, count: 3, except: ['2026-01-06'] }, '2026-01-01', '2027-01-01'),
    ['2026-01-05', '2026-01-07'],
  );
  assert.deepEqual(days({ also: ['2026-03-01'] }, '2026-01-01', '2027-01-01'), [
    '2026-01-05',
    '2026-03-01',
  ]);
  assert.equal(timesBefore({ date: '2026-01-05', repeat: 'weekly' }, '2026-01-26'), 3);
});

test('months without a day are left out', () => {
  assert.deepEqual(days({ date: '2026-01-31', repeat: 'monthly' }, '2026-01-01', '2026-06-01'), [
    '2026-01-31',
    '2026-03-31',
    '2026-05-31',
  ]);
  assert.deepEqual(days({ date: '2024-02-29', repeat: 'yearly' }, '2024-01-01', '2033-01-01'), [
    '2024-02-29',
    '2028-02-29',
    '2032-02-29',
  ]);
  assert.deepEqual(days({ date: '1950-03-01', repeat: 'yearly' }, '2026-01-01', '2026-12-31'), [
    '2026-03-01',
  ]);
});

/** Examples of RFC 5545, 3.8.5.3 */
test('rules of other calendars', () => {
  assert.deepEqual(first('FREQ=MONTHLY;COUNT=10;BYDAY=1FR', '1997-09-05', 4), [
    '1997-09-05',
    '1997-10-03',
    '1997-11-07',
    '1997-12-05',
  ]);
  assert.deepEqual(first('FREQ=MONTHLY;INTERVAL=2;COUNT=10;BYDAY=1SU,-1SU', '1997-09-07', 5), [
    '1997-09-07',
    '1997-09-28',
    '1997-11-02',
    '1997-11-30',
    '1998-01-04',
  ]);
  assert.deepEqual(first('FREQ=MONTHLY;BYMONTHDAY=-3', '1997-09-28', 3), [
    '1997-09-28',
    '1997-10-29',
    '1997-11-28',
  ]);
  assert.deepEqual(first('FREQ=MONTHLY;COUNT=3;BYDAY=TU,WE,TH;BYSETPOS=3', '1997-09-04'), [
    '1997-09-04',
    '1997-10-07',
    '1997-11-06',
  ]);
  assert.deepEqual(first('FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-2', '1997-09-29', 3), [
    '1997-09-29',
    '1997-10-30',
    '1997-11-27',
  ]);
  assert.deepEqual(first('FREQ=YEARLY;BYDAY=TH;BYMONTH=3', '1997-03-13', 4), [
    '1997-03-13',
    '1997-03-20',
    '1997-03-27',
    '1998-03-05',
  ]);
  assert.deepEqual(first('FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13', '1998-02-13', 3), [
    '1998-02-13',
    '1998-03-13',
    '1998-11-13',
  ]);
  assert.deepEqual(first('FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO', '1997-08-05'), [
    '1997-08-05',
    '1997-08-10',
    '1997-08-19',
    '1997-08-24',
  ]);
  assert.deepEqual(first('FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU', '1997-08-05'), [
    '1997-08-05',
    '1997-08-17',
    '1997-08-19',
    '1997-08-31',
  ]);
  assert.deepEqual(
    first('FREQ=DAILY;BYMONTH=1;UNTIL=20000131T140000Z', '1998-01-01', 40).at(31),
    ['1999-01-01'][0],
  );
});

test('a rule becomes ours when it can', () => {
  const ours = (rule, date = '2026-01-05') => repeatFrom(rule, date);
  assert.deepEqual(ours('FREQ=WEEKLY;BYDAY=MO'), { repeat: 'weekly' });
  assert.deepEqual(ours('FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;COUNT=4'), {
    ...{ repeat: 'weekly', every: 2, count: 4, days: [1, 3] },
  });
  assert.deepEqual(ours('FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR'), {
    ...{ repeat: 'weekly', days: [1, 2, 3, 4, 5] },
  });
  assert.deepEqual(ours('FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=5'), { repeat: 'yearly' });
  assert.deepEqual(ours('FREQ=MONTHLY;BYDAY=1MO;UNTIL=20270101'), {
    ...{ repeat: 'monthly', rule: 'FREQ=MONTHLY;BYDAY=1MO' },
  });
  assert.equal(
    ruleText(ours('FREQ=WEEKLY;INTERVAL=2;BYDAY=WE,MO')),
    'FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE',
  );
  assert.equal(readRule('nonsense'), null);
  assert.deepEqual(ours('FREQ=HOURLY'), { repeat: 'never' });
});

test('a rule that never fits has an end', () => {
  assert.deepEqual(first('FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30', '2026-01-05', 5, '2100-01-01'), [
    '2026-01-05',
  ]);
});

test('a day has the same year, month and date as in a calendar', () => {
  for (let day = -350_000; day < 2_900_000; day += 97) {
    const date = new Date(day * 86_400_000);
    const parts = [date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()];
    assert.deepEqual(partsOf(day), parts, String(day));
  }
  // Every number has a name with four digits for the year.
  assert.equal(keyOfDay(1e20), '9999-12-31');
  assert.equal(keyOfDay(LAST_DAY), '9999-12-31');
  assert.equal(keyOfDay(-1e20), '1000-01-01');
});

test('a row with a number of times ends on the same day, from wherever one looks', () => {
  const rules = [
    ...['FREQ=DAILY;INTERVAL=3', 'FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,FR;WKST=SU', 'FREQ=WEEKLY'],
    ...[
      'FREQ=MONTHLY;BYDAY=-1FR',
      'FREQ=YEARLY',
      'FREQ=DAILY;BYMONTH=3',
      'FREQ=MONTHLY;INTERVAL=5',
    ],
  ];
  for (const rule of rules)
    for (const count of [1, 2, 3, 40]) {
      const event = { date: '2026-01-07', ...repeatFrom(`${rule};COUNT=${count}`, '2026-01-07') };
      const all = days(event, '2026-01-01', '2300-01-01');
      assert.equal(all.length, count, `${rule} ${count}`);
      const last = numberOfDay(all.at(-1));
      assert.deepEqual(daysBetween({ ...event }, last - 1, last + 9000).at(-1), last);
      assert.deepEqual(daysBetween({ ...event }, last + 1, last + 9000), []);
    }
});

test('rules with very large numbers are looked at quickly', () => {
  const rules = [
    ...['FREQ=DAILY;INTERVAL=3;COUNT=49000', 'FREQ=WEEKLY;BYDAY=MO,TU,WE;COUNT=900000'],
    ...['FREQ=DAILY;BYMONTH=1,2;COUNT=9000', 'FREQ=MONTHLY;BYDAY=1MO', 'FREQ=YEARLY;INTERVAL=2'],
    ...[`FREQ=DAILY;INTERVAL=${'9'.repeat(400)}`, `FREQ=YEARLY;INTERVAL=${'9'.repeat(400)}`],
    `FREQ=MONTHLY;BYDAY=${'1MO,'.repeat(20_000)}`,
  ];
  const events = rules.flatMap((rule) =>
    Array.from({ length: 60 }, () => ({
      date: '1000-01-06',
      ...repeatFrom(rule, '1000-01-06'),
    })),
  );
  const start = performance.now();
  for (let round = 0; round < 20; round++)
    for (const event of events)
      daysBetween(event, numberOfDay('2026-01-01'), numberOfDay('2026-01-31'));
  assert.ok(performance.now() - start < 6000, `${performance.now() - start} ms`);
});
