import assert from 'node:assert/strict';
import { test } from 'node:test';
import { eventsFrom } from '../shell/src/data/event-files.js';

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
    { title: 'New Year', date: '2027-01-01', start: 540, end: 600, repeat: 'never' },
  ]);
  assert.deepEqual(eventsFrom('no calendar'), []);
});
