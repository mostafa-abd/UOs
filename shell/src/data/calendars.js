/** The calendars and what is in them. An event belongs to one by its id. */
import { prefs, setPref } from '../core/prefs.js';
import { freshUid } from '../core/series.js';
import { system } from '../core/system.js';
import { COLOR } from './birthdays.js';
import { calendarEvents } from './demo.js';

/** The first three have their names as ids, because the events of all versions say so. */
export const usualCalendars = [
  { id: 'Home', name: 'Home', color: '#0a84ff' },
  { id: 'Work', name: 'Work', color: '#bf3fd6' },
  { id: 'Family', name: 'Family', color: '#ff9500' },
];
export const birthdays = { id: 'birthdays', name: 'Birthdays', color: COLOR };
export const calendarColors = [
  ...['#0a84ff', '#bf3fd6', '#ff9500', '#ff3b30', '#34c759'],
  ...['#a2845e', '#00a6c4', '#ff2d78', '#5b626a'],
];

export const localCalendars = () => (prefs.calendars?.length ? prefs.calendars : usualCalendars);
export const allCalendars = () => localCalendars();

/** An event whose calendar is gone is in the first one, as it always was. */
export const calendarOf = ({ calendar }) =>
  allCalendars().find(({ id }) => id === calendar) ?? allCalendars()[0];
export const colorOf = (event) => event.color ?? calendarOf(event).color;

/* ---------- Showing ---------- */

export const isHidden = (id) => prefs.hiddenCalendars.includes(id);
export const toggleCalendar = (id) =>
  setPref(
    'hiddenCalendars',
    isHidden(id)
      ? prefs.hiddenCalendars.filter((one) => one !== id)
      : [...prefs.hiddenCalendars, id],
  );

export const allEvents = () => (system ? prefs.events : [...calendarEvents, ...prefs.events]);
export const shownEvents = () => {
  const all = allEvents();
  return prefs.hiddenCalendars.length
    ? all.filter((event) => !isHidden(calendarOf(event).id))
    : all;
};
export const eventWith = (id) => prefs.events.find((event) => String(event.id) === String(id));
export const keepEvents = (events) => setPref('events', events);

/* ---------- Changing ---------- */

/** Adds a calendar or changes one: { id, name, color }. Answers with its id. */
export function saveCalendar({ id = `calendar-${Date.now()}`, name, color }) {
  const list = localCalendars();
  setPref(
    'calendars',
    list.some((one) => one.id === id)
      ? list.map((one) => (one.id === id ? { ...one, name, color } : one))
      : [...list, { id, name, color }],
  );
  return id;
}

export const eventsIn = (id) => prefs.events.filter((event) => calendarOf(event).id === id);

export function deleteCalendar(id) {
  const gone = new Set(eventsIn(id));
  const list = localCalendars().filter((one) => one.id !== id);
  if (!list.length) return;
  keepEvents(prefs.events.filter((event) => !gone.has(event)));
  setPref('calendars', list);
}

/** Every event has a name that is the same in all files, so it can be found again in another one. */
export function withUids(events) {
  const uids = new Map();
  const uidOf = (event) => {
    if (!uids.has(event.id)) uids.set(event.id, event.uid ?? freshUid());
    return uids.get(event.id);
  };
  for (const event of events) if (event.of == null) uidOf(event);
  return events.map((event) => {
    const uid = uids.get(event.of) ?? uidOf(event);
    return event.uid === uid ? event : { ...event, uid };
  });
}
