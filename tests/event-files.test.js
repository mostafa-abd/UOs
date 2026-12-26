import assert from 'node:assert/strict';
import { test } from 'node:test';
import { momentIn } from '../shell/src/core/event-zones.js';
import { numberOfDay } from '../shell/src/core/repeats.js';
import {
  eventsFrom,
  readCalendar,
  readLength,
  settled,
  writeCalendar,
} from '../shell/src/data/event-files.js';
import { zoneNamed } from '../shell/src/data/zone-files.js';

const file = (...lines) => ['BEGIN:VCALENDAR', ...lines, 'END:VCALENDAR'].join('\r\n');

test('an event keeps its name, time and repetition', () => {
  const [event] = eventsFrom(
    file(
      'BEGIN:VEVENT',
      'DTSTART;TZID=Africa/Cairo:20261224T093000',
      'DTEND;TZID=Africa/Cairo:20261224T103000',
      'RRULE:FREQ=WEEKLY;BYDAY=TH',
      'SUMMARY:Plan\\, with a very lo',
      ' ng name',
      'BEGIN:VALARM',
      'SUMMARY:Alarm',
      'END:VALARM',
      'END:VEVENT',
    ),
  );
  assert.deepEqual(event, {
    title: 'Plan, with a very long name',
    date: '2026-12-24',
    start: 570,
    end: 630,
    repeat: 'weekly',
    zone: 'Africa/Cairo',
    // An alarm that says nothing about its time is only kept.
    extra: ['BEGIN:VALARM', 'SUMMARY:Alarm', 'END:VALARM'],
  });
});

test('whole days, missing ends and broken events', () => {
  const events = eventsFrom(
    file(
      'BEGIN:VEVENT',
      'DTSTART;VALUE=DATE:20270101',
      'SUMMARY:New Year',
      'END:VEVENT',
      'BEGIN:VEVENT',
      'DTSTART:tomorrow',
      'END:VEVENT',
    ),
  );
  assert.deepEqual(events, [
    { title: 'New Year', date: '2027-01-01', start: 0, end: 0, allDay: true, repeat: 'never' },
  ]);
  assert.deepEqual(eventsFrom('no calendar'), []);
});

const rich = {
  ...{ uid: 'a@b', title: 'Trip, with; all\\', date: '2026-07-01', last: '2026-07-03' },
  ...{ start: 0, end: 0, allDay: true, repeat: 'yearly', until: '2030-07-01' },
  ...{
    except: ['2027-07-01'],
    place: 'Aswan',
    notes: 'First line\nSecond',
    link: 'https://e.org/a',
  },
  ...{ alerts: [-540, 1440], sequence: 2, organizer: { name: 'Mona "M"', address: 'm@e.org' } },
  people: [
    { name: 'Omar; A', address: 'o@e.org', answer: 'yes', more: { ROLE: 'CHAIR' } },
    { name: '', address: 'x@e.org', answer: '' },
  ],
  extra: ['CATEGORIES:Family,Travel', 'X-OTHER;A="b:c":d'],
};

test('an event survives a file with everything that it has', () => {
  const { events } = readCalendar(writeCalendar([rich]));
  const more = { CUTYPE: 'INDIVIDUAL', ROLE: 'REQ-PARTICIPANT' };
  assert.deepEqual(events, [
    {
      ...rich,
      organizer: { name: 'Mona M', address: 'm@e.org' },
      people: [
        { ...rich.people[0], more: { ...more, ROLE: 'CHAIR' } },
        { ...rich.people[1], more },
      ],
    },
  ]);
});

test('rows, changed days and time zones are written', () => {
  const row = {
    ...{ uid: 'r', title: 'Class', date: '2026-01-05', start: 600, end: 660, alerts: [10] },
    ...{ repeat: 'weekly', every: 2, days: [1, 3], count: 9, zone: 'Europe/Berlin' },
  };
  const child = {
    ...{ uid: 'r', title: 'Late', date: '2026-01-07', start: 1400, end: 60, last: '2026-01-08' },
    ...{ was: '2026-01-07', repeat: 'never', zone: 'Europe/Berlin', alerts: [] },
  };
  const text = writeCalendar([row, child], { name: 'School', method: 'PUBLISH' });
  assert.match(text, /\r\nTZID:Europe\/Berlin\r\n/);
  assert.match(text, /RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU/);
  assert.match(text, /RECURRENCE-ID;TZID=Europe\/Berlin:20260107T100000/);
  assert.ok(text.split('\r\n').every((line) => new TextEncoder().encode(line).length <= 75));
  const read = readCalendar(text);
  assert.deepEqual([read.name, read.method, read.isOurs], ['School', 'PUBLISH', true]);
  assert.deepEqual(read.events, [row, child]);
});

test('times of other places', () => {
  const [event] = eventsFrom(
    file('BEGIN:VEVENT', 'DTSTART:20261224T233000Z', 'DURATION:PT90M', 'SUMMARY:A', 'END:VEVENT'),
  );
  const start = momentIn(event.zone, numberOfDay(event.date), event.start);
  assert.equal(start, Date.UTC(2026, 11, 24, 23, 30));
  const end = momentIn(event.zone, numberOfDay(event.last ?? event.date), event.end);
  assert.equal(end - start, 90 * 60_000);
  assert.equal(zoneNamed('W. Europe Standard Time'), 'Europe/Berlin');
  assert.equal(zoneNamed('/citadel.org/20210210_1/Europe/Paris'), 'Europe/Paris');
  const lines = ['BEGIN:STANDARD', 'TZOFFSETTO:+0530', 'END:STANDARD'];
  assert.equal(new Date(momentIn(zoneNamed('Our time', lines), 20000, 330)).getUTCHours(), 0);
  assert.equal(zoneNamed('Nowhere'), null);
  // A row keeps the clock of its place.
  const row = { date: '2026-01-05', start: 0, end: 60, repeat: 'daily', zone: 'Asia/Tokyo' };
  assert.equal(settled(row), row);
});

test('lengths and strange alarms', () => {
  assert.deepEqual(['PT1H30M', '-P1D', 'P1W', '-PT15M', 'soon'].map(readLength), [
    ...[90, -1440, 10080, -15, null],
  ]);
  const { events } = readCalendar(
    file(
      ...['BEGIN:VEVENT', 'DTSTART:20261224T100000', 'BEGIN:VALARM', 'ACTION:DISPLAY'],
      ...['TRIGGER;VALUE=DATE-TIME:20261224T000000Z', 'END:VALARM', 'BEGIN:VALARM'],
      ...['ACTION:AUDIO', 'TRIGGER:-PT1H', 'END:VALARM', 'SUMMARY:After', 'END:VEVENT'],
    ),
  );
  assert.deepEqual(events[0].alerts, [60]);
  assert.equal(events[0].extra.length, 4);
  assert.equal(events[0].title, 'After');
});

test('lengths and years that no calendar has', () => {
  const read = (...lines) =>
    readCalendar(
      file(
        'BEGIN:VEVENT',
        ...lines,
        'END:VEVENT',
        'BEGIN:VEVENT',
        'DTSTART:20260101',
        'END:VEVENT',
      ),
    ).events;
  const far = [
    ['DTSTART:20261224T100000', 'DURATION:P999999999999D'],
    ['DTSTART:20261224T100000', `DURATION:P${'9'.repeat(400)}W`],
    ['DTSTART:99991231T233000Z', 'DTEND:99991231T235959Z'],
    ['DTSTART;VALUE=DATE:99991231', 'DTEND;VALUE=DATE:99991231'],
    [
      'DTSTART:20261224T100000',
      'RRULE:FREQ=DAILY;UNTIL=99991231T235959Z',
      'EXDATE:99991231T235959Z',
    ],
  ];
  for (const lines of far) {
    const events = read(...lines);
    assert.equal(events.length, 2, lines.join());
    const [event] = events.map((one) => settled(one));
    for (const key of [event.date, event.last ?? event.date, event.until ?? event.date])
      assert.match(key, /^\d{4}-\d\d-\d\d$/);
    writeCalendar([{ ...event, uid: 'a' }]);
  }
  // Nothing begins in the year 0, and the others in the file are still read.
  assert.equal(read('DTSTART:00000101').length, 1);
  const [event] = read(
    ...[
      'DTSTART:20261224T100000',
      'BEGIN:VALARM',
      'ACTION:DISPLAY',
      `TRIGGER:-P${'9'.repeat(20)}D`,
    ],
    ...['END:VALARM', 'BEGIN:VALARM', 'ACTION:DISPLAY', 'TRIGGER:-PT5M', 'END:VALARM'],
  );
  assert.deepEqual([event.alerts, event.extra.length], [[5], 4]);
});
