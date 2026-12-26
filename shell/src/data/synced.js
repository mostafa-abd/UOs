/**
 * The events of calendars on servers, as the rest of Calendar knows them. Each file of a server is
 * one event with everything that was changed on single days of it. This part turns files into events,
 * and a changed list of events into files that have to be written or deleted.
 */
import { system } from '../core/system.js';
import { apart, joined } from '../core/series.js';
import { readCalendar, settled, writeCalendar } from './event-files.js';
import { ask, inTurn, onOnline } from './online.js';

const PREFIX = 'online-';
export const isOnline = (id) => String(id).startsWith(PREFIX);

/** [{ id, name, color, account, address, book, readOnly, invites }] */
let calendars = [];
let events = [];
/** Which file an event is in: its id → "book place". */
let homes = new Map();
/** The id of an event by its place, so an open dialog finds it again after it was sent. */
const ids = new Map();
/** The files as they were read, and the events in them. What did not change is not read again. */
let files = new Map();

const listeners = [];
export const onSynced = (listener) => listeners.push(listener);
const tell = () => listeners.forEach((listener) => listener());

export const syncedCalendars = () => calendars;
export const syncedEvents = () => events;

/** A number that is the same after every start, and far away from the times that are ids too. */
export function numberFor(text) {
  let [a, b] = [0xdeadbeef, 0x41c6ce57];
  for (const letter of text) {
    const code = letter.codePointAt(0);
    a = Math.imul(a ^ code, 2654435761);
    b = Math.imul(b ^ code, 1597334677);
  }
  return 2 ** 52 + (b >>> 12) * 2 ** 32 + (a >>> 0);
}

function idAt(name) {
  if (!ids.has(name)) ids.set(name, numberFor(name));
  return ids.get(name);
}

/** The events of one file. A server says itself when there is no reminder. */
export function eventsOf(text, calendar, home) {
  const list = readCalendar(text).events.map((event) => ({
    ...settled(event),
    ...{ calendar, id: idAt(`${home} ${event.was ?? ''}`) },
  }));
  return joined(list, () => 0);
}

/** The same for a file that a server has. One that cannot be read shows nothing, and stays there. */
function eventsIn(text, calendar, home) {
  try {
    return eventsOf(text, calendar, home);
  } catch (error) {
    console.warn('An event of a server cannot be read:', error);
    return [];
  }
}

/* ---------- Reading ---------- */

function take(books) {
  const [nextFiles, nextHomes, next] = [new Map(), new Map(), []];
  calendars = books.map(({ items: _, ...book }) => ({
    ...book,
    id: `${PREFIX}${book.book}`,
    color: book.color || '#5b626a',
    // Only an address can invite.
    invites: book.invites && book.address.includes('@'),
  }));
  for (const [at, { book, items }] of books.entries())
    for (const { place, text } of items) {
      const home = `${book} ${place}`;
      const known = files.get(home);
      const file =
        known?.text === text ? known : { text, events: eventsIn(text, calendars[at].id, home) };
      nextFiles.set(home, file);
      for (const event of file.events) {
        nextHomes.set(event.id, home);
        next.push(event);
      }
    }
  [files, homes, events] = [nextFiles, nextHomes, next];
}

/** Changes from here that are not written yet. A list that was read before them is an old one. */
let pending = 0;
let isLate = false;
let loading = null;

export function loadSynced() {
  loading ??= inTurn(async () => {
    try {
      const books = await ask('books', { what: 'calendar' });
      if (pending) isLate = true;
      else {
        take(books);
        tell();
      }
    } finally {
      loading = null;
    }
  }).catch(() => {});
  return loading;
}

function written() {
  if (--pending || !isLate) return;
  isLate = false;
  loadSynced();
}

/* ---------- Writing ---------- */

const rootOf = ({ id, of }) => of ?? id;

/**
 * What has to be done on the servers so that `before` becomes `after`:
 * [{ home, calendar, events }]. Without `events` a file is deleted, and without `home` it is new.
 */
export function differences(before, after, homeOf) {
  const group = (list) => {
    const groups = new Map();
    for (const event of list) {
      const home = homeOf(rootOf(event));
      const isHere = home && event.calendar === `${PREFIX}${home.split(' ')[0]}`;
      const key = isHere ? home : `new ${rootOf(event)} ${event.calendar}`;
      if (!groups.has(key))
        groups.set(key, { home: isHere ? home : null, calendar: event.calendar, events: [] });
      groups.get(key).events.push(event);
    }
    return groups;
  };
  const [old, next] = [group(before), group(after)];
  const gone = [...old].filter(([key]) => !next.has(key)).map(([, one]) => one);
  const isSame = (one, other) =>
    one.events.length === other?.events.length &&
    one.events.every(
      (event, i) =>
        event === other.events[i] || JSON.stringify(event) === JSON.stringify(other.events[i]),
    );
  return [
    ...gone.map(({ home, calendar }) => ({ home, calendar, events: null })),
    ...[...next].filter(([key, one]) => !isSame(one, old.get(key))).map(([, one]) => one),
  ];
}

const calendarWith = (id) => calendars.find((one) => one.id === id);

/** Servers that invite people have to know who does it. */
const withOrganizer = (event) => {
  const calendar = calendarWith(event.calendar);
  return calendar?.invites && event.people?.length && !event.organizer
    ? { ...event, organizer: { name: '', address: calendar.address } }
    : event;
};

/**
 * Keeps a new list of the events on servers. Each has its `uid`. `failed(events, error)` gets those
 * that could not be written, so that nothing is lost.
 */
export function keepSynced(list, failed) {
  const next = list.map(withOrganizer);
  const jobs = differences(events, next, (id) => homes.get(id)).filter(
    ({ calendar }) => calendarWith(calendar) && !calendarWith(calendar).readOnly,
  );
  if (!jobs.length) return;
  events = next;
  pending += jobs.length;
  for (const { home, calendar, events: own } of jobs) {
    const { account, book } = calendarWith(calendar);
    inTurn(async () => {
      // Its place is known when an earlier change was written.
      const last = own && homes.get(rootOf(own[0]));
      const here = home ?? (last?.startsWith(`${book} `) ? last : null);
      const place = here?.slice(book.length + 1);
      if (!own) {
        for (const [id, one] of homes) if (one === home) homes.delete(id);
        files.delete(home);
        return ask('delete', { account, book, place });
      }
      const text = writeCalendar(apart(own));
      const answer = await ask('put', { account, book, place, uid: own[0].uid, text });
      const now = `${book} ${answer.place}`;
      files.set(now, { text, events: own });
      for (const event of own) {
        homes.set(event.id, now);
        ids.set(`${now} ${event.was ?? ''}`, event.id);
      }
      return null;
    })
      .catch((error) => {
        failed(own ?? [], error);
        isLate = true;
      })
      .finally(written);
  }
}

/** Reads the calendars when the desktop had time to start, and each time when they changed. */
export function startSynced() {
  onOnline(({ changed }) => changed === 'calendar' && loadSynced());
  setTimeout(loadSynced, system ? 8000 : 0);
}
