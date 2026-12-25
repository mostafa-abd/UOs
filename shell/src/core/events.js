/**
 * Events of the calendar, with no DOM. An event is
 * { id, title, date: '2026-12-23', start, end, color, repeat }, with times in minutes of the day.
 */
import { t } from './language.js';
import { twelveHours } from './region.js';

export const repeats = {
  never: 'Never',
  daily: 'Every Day',
  weekly: 'Every Week',
  monthly: 'Every Month',
  yearly: 'Every Year',
};

const two = (number) => String(number).padStart(2, '0');

/** The day in the form of a date field. It is the day of this place, not of UTC. */
export const dayKey = (date) =>
  `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;

export const toClock = (minutes) => `${two(Math.floor(minutes / 60))}:${two(minutes % 60)}`;
export function fromClock(text) {
  const [hours, minutes] = text.split(':').map(Number);
  return hours * 60 + minutes;
}

/** Such as 9:30 AM, or 09:30 where the day has 24 hours. */
export function timeName(minutes) {
  if (!twelveHours()) return toClock(minutes % 1440);
  const hour = Math.floor(minutes / 60);
  const rest = minutes % 60 ? `:${two(minutes % 60)}` : '';
  return `${hour % 12 || 12}${rest} ${t(hour % 24 < 12 ? 'AM' : 'PM')}`;
}

function happensOn(event, date) {
  const key = dayKey(date);
  if (key <= event.date) return key === event.date;
  const [year, month, day] = event.date.split('-').map(Number);
  // A month without the 31st skips the event, as in other calendars.
  switch (event.repeat) {
    case 'daily':
      return true;
    case 'weekly':
      return new Date(year, month - 1, day).getDay() === date.getDay();
    case 'monthly':
      return date.getDate() === day;
    case 'yearly':
      return date.getDate() === day && date.getMonth() === month - 1;
    default:
      return false;
  }
}

export const eventsOn = (events, date) =>
  events.filter((event) => happensOn(event, date)).sort((a, b) => a.start - b.start);

/**
 * The events of a day for a short list. With more than `most`, what is over leaves first, and
 * `left` says how many did not fit.
 */
export function shortDay(events, minute, most) {
  if (events.length <= most) return { shown: events, left: 0 };
  const next = events.filter((event) => event.allDay || event.end > minute);
  return { shown: next.slice(0, most), left: Math.max(0, next.length - most) };
}

/** Events that begin in the minute of `now`, or `before` minutes after it. */
export function dueAt(events, now, before = 0) {
  const time = new Date(now.getTime() + before * 60_000);
  const minute = time.getHours() * 60 + time.getMinutes();
  return eventsOn(events, time).filter((event) => event.start === minute);
}

/**
 * Puts events that overlap next to each other. Returns [{ event, column, columns }], where
 * `columns` is how many share the width.
 */
export function layOut(events) {
  const placed = [];
  let group = [];
  let groupEnd = -1;
  const close = () => {
    const columns = Math.max(0, ...group.map((entry) => entry.column + 1));
    group.forEach((entry) => (entry.columns = columns));
    group = [];
  };
  for (const event of [...events].sort((a, b) => a.start - b.start || b.end - a.end)) {
    if (event.start >= groupEnd) close();
    const taken = group.filter((entry) => entry.event.end > event.start);
    let column = 0;
    while (taken.some((entry) => entry.column === column)) column++;
    const entry = { event, column, columns: 1 };
    group.push(entry);
    placed.push(entry);
    groupEnd = Math.max(group.length > 1 ? groupEnd : -1, event.end);
  }
  close();
  return placed;
}
