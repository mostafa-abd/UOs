/**
 * Events of the calendar, with no DOM. An event is
 * { id, title, date: '2026-12-23', start, end, calendar, repeat }, with times in minutes of the day.
 * It may have more: `allDay`, the day on which it ends as `last`, `place`, `notes`, `link`, `alerts`
 * in minutes before it, `people` with their `organizer`, and what repeats.js knows. `zone` is the time
 * zone that its times belong to, and without one they are those of this computer. One event of a row
 * that was changed is an event of its own: `of` is the id of the row, and `was` is its usual day.
 */
import { between, isZone, ownZone } from './event-zones.js';
import { t } from './language.js';
import { twelveHours } from './region.js';
import { addDays, daysBetween, doesRepeat, keyOfDay, numberOfDay } from './repeats.js';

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

/* ---------- When ---------- */

/** So long before an event is told, in minutes, when nobody chose something else. */
const USUAL_ALERTS = [10, 0];
export const alertsOf = ({ alerts, allDay }) => alerts ?? (allDay ? [] : USUAL_ALERTS);

/**
 * The parts of one event on the days between two numbers of days. An event over midnight has one for
 * each day. `on` is the day of its row that a part belongs to, `first` is the day here on which that
 * one begins, and `isFirst` says that the part is its beginning.
 */
function partsBetween(event, from, to) {
  const length = event.last ? Math.max(0, numberOfDay(event.last) - numberOfDay(event.date)) : 0;
  const here = !event.allDay && event.zone && ownZone();
  const isAway = here && here !== event.zone && isZone(event.zone);
  const around = isAway ? 1 : 0;
  const parts = [];
  for (const day of daysBetween(event, from - length - around, to + around)) {
    let [begin, days, start, end] = [day, length, event.start, event.end];
    if (isAway) {
      const first = between(event.zone, here, day, event.start);
      const last = between(event.zone, here, day + length, event.end);
      [begin, days, start, end] = [first.day, last.day - first.day, first.minutes, last.minutes];
    }
    for (let at = Math.max(0, from - begin); at <= days && begin + at <= to; at++) {
      const isFirst = at === 0;
      const isLast = at === days;
      if (isLast && !isFirst && !event.allDay && !end) continue;
      parts.push({
        ...event,
        ...{ on: keyOfDay(day), first: keyOfDay(begin), day: keyOfDay(begin + at), isFirst },
        start: event.allDay || !isFirst ? 0 : start,
        end: event.allDay ? 0 : isLast ? end : 1440,
        // A day in the middle of a journey is a whole one.
        allDay: Boolean(event.allDay) || (!isFirst && !isLast),
      });
    }
  }
  return parts;
}

/** All parts between two days, as a map from "2026-12-23" to a list that is in order. */
export function eventsBetween(events, from, to) {
  const [first, last] = [numberOfDay(from), numberOfDay(to)];
  const days = new Map();
  for (const event of events)
    for (const part of partsBetween(event, first, last)) {
      if (days.has(part.day)) days.get(part.day).push(part);
      else days.set(part.day, [part]);
    }
  for (const list of days.values()) list.sort((a, b) => a.start - b.start);
  return days;
}

export const eventsOn = (events, date) => {
  const key = dayKey(date);
  return eventsBetween(events, key, key).get(key) ?? [];
};

/**
 * The events of a day for a short list. With more than `most`, what is over leaves first, and
 * `left` says how many did not fit.
 */
export function shortDay(events, minute, most) {
  if (events.length <= most) return { shown: events, left: 0 };
  const next = events.filter((event) => event.allDay || event.end > minute);
  return { shown: next.slice(0, most), left: Math.max(0, next.length - most) };
}

/** The moment when a part begins, in milliseconds. */
function momentOf({ day, start }) {
  const [year, month, date] = day.split('-').map(Number);
  return new Date(year, month - 1, date, 0, start).getTime();
}

/** What is to be told after `from` and until `to`: [{ event, before }], with `before` in minutes. */
export function alertsBetween(events, from, to) {
  const byTime = new Map();
  for (const event of events)
    for (const before of new Set(alertsOf(event)))
      byTime.set(before, [...(byTime.get(before) ?? []), event]);
  const found = [];
  for (const [before, list] of byTime) {
    const [start, end] = [from + before * 60_000, to + before * 60_000];
    const days = eventsBetween(list, dayKey(new Date(start)), dayKey(new Date(end)));
    for (const event of [...days.values()].flat()) {
      const moment = momentOf(event);
      if (event.isFirst && moment > start && moment <= end) found.push({ event, before });
    }
  }
  return found.sort((a, b) => momentOf(a.event) - momentOf(b.event));
}

/** Whether nothing of an event comes any more after a day, for old things that need no room. */
export function isOver(event, key) {
  if (doesRepeat(event)) {
    if (event.until) return addDays(event.until, 1) < key;
    return Boolean(event.count) && !daysBetween(event, numberOfDay(key), 80_000).length;
  }
  return (event.last ?? event.date) < key;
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
