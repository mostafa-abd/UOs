/** Reads the events of an .ics file, with no DOM. What the calendar cannot keep is left out. */
import { dayKey } from '../core/events.js';

const REPEATS = { DAILY: 'daily', WEEKLY: 'weekly', MONTHLY: 'monthly', YEARLY: 'yearly' };
const MOST = 500;

/** Long lines are folded: the next one begins with a space. */
const linesOf = (text) => text.replace(/\r?\n[ \t]/g, '').split(/\r?\n/);
const plain = (value) =>
  value.replace(/\\([\\;,nN])/g, (_, letter) => (/n/i.test(letter) ? ' ' : letter)).trim();

/** "20261224T093000Z" or "20261224": { date: Date, isDay }. Times without a Z are of this place. */
function timeOf(value) {
  const parts = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)(Z?))?$/.exec(value.trim());
  if (!parts) return null;
  const [year, month, day, hour, minute] = parts.slice(1, 6).map((part) => Number(part ?? 0));
  const date = parts[7]
    ? new Date(Date.UTC(year, month - 1, day, hour, minute))
    : new Date(year, month - 1, day, hour, minute);
  return Number.isNaN(date.getTime()) ? null : { date, isDay: !parts[4] };
}

const minutesOf = (date) => date.getHours() * 60 + date.getMinutes();

function eventOf(fields) {
  const start = timeOf(fields.DTSTART ?? '');
  if (!start) return null;
  const end = timeOf(fields.DTEND ?? '');
  const date = dayKey(start.date);
  const from = start.isDay ? 9 * 60 : minutesOf(start.date);
  const isSameDay = end && !end.isDay && dayKey(end.date) === date;
  const until = isSameDay ? minutesOf(end.date) : from + 60;
  const every = /(?:^|;)FREQ=([A-Z]+)/.exec(fields.RRULE ?? '')?.[1];
  return {
    title: plain(fields.SUMMARY ?? '').slice(0, 200) || 'Event',
    date,
    start: from,
    end: Math.min(24 * 60, Math.max(until, from + 15)),
    repeat: REPEATS[every] ?? 'never',
  };
}

export function eventsFrom(text) {
  const events = [];
  let fields = null;
  let inside = 0;
  for (const line of linesOf(text)) {
    const [, name, value] = /^([A-Za-z-]+)(?:;[^:]*)?:(.*)$/.exec(line) ?? [];
    if (!name) continue;
    const key = name.toUpperCase();
    if (key === 'BEGIN' && value === 'VEVENT') fields = {};
    // An alarm inside of an event has fields with the same names.
    else if (key === 'BEGIN' && fields) inside++;
    else if (key === 'END' && value === 'VEVENT' && fields) {
      const event = eventOf(fields);
      if (event && events.length < MOST) events.push(event);
      fields = null;
      inside = 0;
    } else if (key === 'END' && fields) inside--;
    else if (fields && !inside) fields[key] ??= value;
  }
  return events;
}
