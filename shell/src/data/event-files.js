/**
 * The files of calendars (iCalendar, RFC 5545), read and written with no DOM. They come from other
 * programs, from the servers of calendars and with invitations. What Calendar does not know stays in
 * `extra`, line by line, and is written again, so nothing of another calendar is lost here.
 */
import { alertsOf } from '../core/events.js';
import { clockIn, momentIn, ownZone } from '../core/event-zones.js';
import { addDays, keyOfDay, numberOfDay, repeatFrom, ruleText } from '../core/repeats.js';
import { without } from '../core/series.js';
import { fold } from './vcard.js';
import { zoneLines, zoneNamed } from './zone-files.js';

/** A file can have the events of many years. */
const MOST = 20_000;
const LONGEST = 20_000;
/** A length of a hundred years, in minutes. Nothing in a calendar is longer. */
const LONGEST_TIME = 36_525 * 1440;
const MOST_ALERTS = 50;
const MOST_ZONES = 200;
const OURS = '//Universal OS//';

/* ---------- Lines ---------- */

/** Long lines are folded: the next one begins with a space. */
const linesOf = (text) => text.replace(/\r?\n[ \t]/g, '').split(/\r?\n/);
const plain = (value) =>
  value.replace(/\\([\\;,nN])/g, (_, letter) => (/n/i.test(letter) ? '\n' : letter)).trim();
const oneLine = (value) => plain(value).replace(/\s+/g, ' ');
const escaped = (text) =>
  String(text)
    .replace(/[\\;,]/g, '\\$&')
    .replace(/\r?\n/g, '\\n');
/** Control letters would break the lines of a file. */
const quoted = (text) => `"${String(text).replace(/["\p{Cc}]/gu, '')}"`;

/** One line as { key, params, value }. A colon can stand in quotes in front of the value. */
function readLine(line) {
  const [, head, value] = /^((?:"[^"]*"|[^":])*):(.*)$/s.exec(line) ?? [];
  if (!head) return null;
  const [name, ...rest] = head.match(/(?:"[^"]*"|[^";])+/g) ?? [];
  if (!name) return null;
  const params = {};
  for (const part of rest) {
    const at = part.indexOf('=');
    if (at > 0) params[part.slice(0, at).toUpperCase()] = part.slice(at + 1).replaceAll('"', '');
  }
  return { key: name.toUpperCase(), params, value };
}

/* ---------- Times ---------- */

/** "20261224T093000Z" or "20261224" as { day, minutes, zone, isDay }. */
function readTime(value, params, zones) {
  const parts = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)?(Z?))?$/.exec(value.trim());
  if (!parts) return null;
  const [, year, month, date, hour, minute, , utc] = parts;
  if (Number(year) < 1000 || Number(hour ?? 0) > 24 || Number(minute ?? 0) > 59) return null;
  if (Number(month) > 12 || !Number(month) || Number(date) > 31 || !Number(date)) return null;
  const day = numberOfDay(`${year}-${month}-${date}`);
  if (hour === undefined) return { day, minutes: 0, isDay: true };
  const minutes = Number(hour) * 60 + Number(minute);
  const zone = utc ? 'UTC' : params.TZID ? (zones.get(params.TZID) ?? null) : null;
  return { day, minutes, ...(zone && { zone }), isDay: false };
}

/** "PT1H30M" or "-P1D" in minutes, or null. What is too long ends at the longest time. */
export function readLength(text) {
  const parts = /^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(
    text.trim(),
  );
  if (!parts) return null;
  const [weeks, days, hours, minutes] = parts.slice(2, 6).map((part) => Number(part ?? 0));
  const size = Math.min(LONGEST_TIME, ((weeks * 7 + days) * 24 + hours) * 60 + minutes);
  return parts[1] === '-' ? -size : size;
}

function lengthText(minutes) {
  const size = Math.abs(minutes);
  const [days, rest] = [Math.floor(size / 1440), size % 1440];
  const time = rest
    ? `T${rest >= 60 ? `${Math.floor(rest / 60)}H` : ''}${rest % 60 ? `${rest % 60}M` : ''}`
    : '';
  return `${minutes < 0 ? '-' : ''}P${days ? `${days}D` : ''}${time || (days ? '' : 'T0M')}`;
}

const two = (number) => String(number).padStart(2, '0');
const digits = (day) => keyOfDay(day).replaceAll('-', '');
const timeText = (day, minutes) =>
  `${digits(day)}T${two(Math.floor(minutes / 60))}${two(minutes % 60)}00`;
const momentText = (time) => new Date(time).toISOString().replace(/[-:]|\.\d+/g, '');

/** The same time on the clocks of another place. */
const turned = (time, zone) =>
  !time.zone || !zone || time.zone === zone
    ? time
    : { ...clockIn(zone, momentIn(time.zone, time.day, time.minutes)), zone };

/* ---------- Reading ---------- */

const personFrom = ({ params, value }) => ({
  name: (params.CN ?? '').slice(0, 200),
  address: value
    .replace(/^mailto:/i, '')
    .trim()
    .slice(0, 254),
});
const answers = {
  ACCEPTED: 'yes',
  TENTATIVE: 'maybe',
  DECLINED: 'no',
};
const KNOWN_PARAMS = ['CN', 'PARTSTAT', 'RSVP'];

const LINES = new Set([
  ...['UID', 'DTSTAMP', 'DTSTART', 'DTEND', 'DURATION', 'SUMMARY', 'LOCATION', 'DESCRIPTION'],
  ...['URL', 'RRULE', 'EXDATE', 'RDATE', 'RECURRENCE-ID', 'SEQUENCE', 'ORGANIZER', 'ATTENDEE'],
]);

/** The minutes before the start of a simple alarm, or null for one that is kept as it is. */
function alertFrom(lines) {
  const alarm = lines.map(readLine).filter(Boolean);
  const get = (key) => alarm.find((line) => line.key === key);
  const trigger = get('TRIGGER');
  if (!trigger || !/^(DISPLAY|AUDIO)$/i.test(get('ACTION')?.value ?? '')) return null;
  if (trigger.params.RELATED === 'END' || get('REPEAT')) return null;
  const length = readLength(trigger.value);
  return length == null || Math.abs(length) === LONGEST_TIME ? null : -length || 0;
}

/** `parts` are the lines of one event, and `alarms` the lines of each alarm in it. */
function eventFrom(lines, alarms, zones) {
  const all = lines.map((line) => ({ line, ...readLine(line) })).filter(({ key }) => key);
  const get = (key) => all.find((line) => line.key === key);
  const text = (key, longest = LONGEST) => oneLine(get(key)?.value ?? '').slice(0, longest);
  const start = get('DTSTART') && readTime(get('DTSTART').value, get('DTSTART').params, zones);
  if (!start) return null;
  const date = keyOfDay(start.day);
  const event = { title: text('SUMMARY', 200) || 'Event', date, start: start.minutes };

  let end = get('DTEND') && readTime(get('DTEND').value, get('DTEND').params, zones);
  const length = !end && get('DURATION') ? readLength(get('DURATION').value) : null;
  if (length > 0) {
    const minutes = start.day * 1440 + start.minutes + length;
    end = { ...start, day: Math.floor(minutes / 1440), minutes: minutes % 1440 };
  }
  if (start.isDay) {
    // In a file, the end is the day after the last one.
    const last = Math.max(start.day, (end?.day ?? start.day + 1) - 1);
    Object.assign(event, {
      end: 0,
      allDay: true,
      ...(last > start.day && { last: keyOfDay(last) }),
    });
  } else {
    let close = end && !end.isDay ? turned(end, start.zone) : null;
    if (!close || close.day * 1440 + close.minutes < start.day * 1440 + start.minutes)
      close = { day: start.day, minutes: Math.min(1440, start.minutes + 60) };
    const isMidnight = close.day === start.day + 1 && !close.minutes;
    event.end = isMidnight ? 1440 : close.minutes;
    if (close.day > start.day && !isMidnight) event.last = keyOfDay(close.day);
    if (start.zone) event.zone = start.zone;
  }

  const rule = get('RRULE')?.value ?? '';
  event.repeat = 'never';
  if (rule) {
    Object.assign(event, repeatFrom(rule, date));
    const until = readTime(/UNTIL=([^;]+)/i.exec(rule)?.[1] ?? '', {}, zones);
    if (until && event.repeat !== 'never') {
      const here = turned(until, start.zone ?? ownZone());
      const isEarly = !until.isDay && !start.isDay && here.minutes < start.minutes;
      event.until = keyOfDay(here.day - (isEarly ? 1 : 0));
    }
  }
  const daysOf = (key) => [
    ...new Set(
      all
        .filter((line) => line.key === key)
        .flatMap(({ value, params }) =>
          value.split(',').map((one) => readTime(one.split('/')[0], params, zones)),
        )
        .filter(Boolean)
        .map((time) => keyOfDay(turned(time, start.zone).day)),
    ),
  ];
  const [except, also] = [daysOf('EXDATE'), daysOf('RDATE')];
  if (except.length) event.except = except;
  if (also.length) event.also = also;
  const [was] = daysOf('RECURRENCE-ID');
  if (was) event.was = was;

  if (text('UID')) event.uid = text('UID', 1000);
  if (text('LOCATION')) event.place = text('LOCATION', 500);
  const notes = plain(get('DESCRIPTION')?.value ?? '').slice(0, LONGEST);
  if (notes) event.notes = notes;
  if (text('URL')) event.link = text('URL', 2000);
  if (Number(get('SEQUENCE')?.value)) event.sequence = Number(get('SEQUENCE').value);
  if (get('ORGANIZER')) event.organizer = personFrom(get('ORGANIZER'));
  const people = all.filter(({ key }) => key === 'ATTENDEE');
  if (people.length)
    event.people = people.slice(0, 500).map((line) => {
      const more = Object.entries(line.params).filter(([key]) => !KNOWN_PARAMS.includes(key));
      return {
        ...personFrom(line),
        answer: answers[line.params.PARTSTAT?.toUpperCase()] ?? '',
        ...(more.length && { more: Object.fromEntries(more) }),
      };
    });

  const alerts = [];
  const extra = all.filter(({ key }) => !LINES.has(key)).map(({ line }) => line);
  for (const alarm of alarms) {
    const before = alertFrom(alarm);
    if (before == null || alerts.length >= MOST_ALERTS) extra.push(...alarm);
    else alerts.push(before);
  }
  event.alerts = [...new Set(alerts)];
  if (extra.length) event.extra = extra;
  return event;
}

/** A whole file: { method, name, color, isOurs, events }. */
export function readCalendar(text) {
  const result = { method: '', name: '', color: '', isOurs: false, events: [] };
  const found = [];
  const zones = { lines: new Map(), get: (name) => zones.known.get(name), known: new Map() };
  const open = [];
  let [event, alarms, alarm, zone] = [null, [], null, null];
  for (const line of linesOf(text)) {
    const [, word, name] = /^(BEGIN|END):\s*([A-Z-]+)\s*$/i.exec(line) ?? [];
    const kind = name?.toUpperCase();
    if (zone) {
      if (word && kind === 'VTIMEZONE') {
        const id = readLine(zone.find((one) => /^TZID[;:]/i.test(one)) ?? '')?.value.trim();
        if (id) zones.lines.set(id, zone);
        zone = null;
      } else zone.push(line);
    } else if (event) {
      if (alarm || (word === 'BEGIN' && kind !== 'VEVENT')) {
        if (word === 'BEGIN') open.push(kind);
        (alarm ??= []).push(line);
        if (word === 'END') open.pop();
        if (!open.length) {
          alarms.push(alarm);
          alarm = null;
        }
      } else if (word === 'END' && kind === 'VEVENT') {
        if (found.length < MOST) found.push([event, alarms]);
        [event, alarms] = [null, []];
      } else if (line) event.push(line);
    } else if (word === 'BEGIN' && kind === 'VEVENT') event = [];
    else if (word === 'BEGIN' && kind === 'VTIMEZONE') zone = [];
    else if (!word) {
      const { key, value } = readLine(line) ?? {};
      if (key === 'PRODID') result.isOurs = value.includes(OURS);
      if (key === 'METHOD') result.method = value.trim().toUpperCase();
      if (key === 'X-WR-CALNAME') result.name = oneLine(value).slice(0, 100);
      if (key === 'X-APPLE-CALENDAR-COLOR') result.color = /^#[\da-f]{6}/i.exec(value)?.[0] ?? '';
    }
  }
  const names = new Set(
    found.flatMap(([lines]) => lines.map((one) => readLine(one)?.params.TZID).filter(Boolean)),
  );
  // To find a zone by its rules takes long. A file of a calendar has a few of them.
  for (const name of [...names].slice(0, MOST_ZONES))
    zones.known.set(name, zoneNamed(name, zones.lines.get(name)));
  result.events = found.map(([lines, list]) => eventFrom(lines, list, zones)).filter(Boolean);
  return result;
}

/**
 * The events of a file as our own calendar keeps them: single ones in the time of this place. An event
 * of another program without a reminder gets the usual ones.
 */
export function eventsFrom(text) {
  const { events, isOurs } = readCalendar(text);
  return events.map((event) => {
    const { alerts, ...rest } = settled(event);
    return alerts.length || isOurs ? { ...rest, alerts } : rest;
  });
}

/**
 * An event in the time of this place. Rows stay in their own time zone, because its summer can begin
 * on another day than ours.
 */
export function settled(event, { rows = false } = {}) {
  const here = ownZone();
  const isRow = event.repeat !== 'never' || event.also?.length;
  if (event.allDay || !event.zone || event.zone === here || (isRow && !rows)) return event;
  const zone = event.zone;
  const day = numberOfDay(event.date);
  const start = turned({ day, minutes: event.start, zone }, here);
  const last = event.last ? numberOfDay(event.last) : day;
  const end = turned({ day: last, minutes: event.end, zone }, here);
  const isMidnight = end.day === start.day + 1 && !end.minutes;
  const away = start.day - day;
  const shift = (list) => list?.map((key) => addDays(key, away));
  const next = {
    ...without(event, ['last']),
    zone: here,
    date: keyOfDay(start.day),
    start: start.minutes,
  };
  next.end = isMidnight ? 1440 : end.minutes;
  if (end.day > start.day && !isMidnight) next.last = keyOfDay(end.day);
  if (away) {
    if (next.until) next.until = addDays(next.until, away);
    if (next.except) next.except = shift(next.except);
    if (next.also) next.also = shift(next.also);
    if (next.days) next.days = next.days.map((one) => (one + away + 7) % 7).sort();
  }
  return next;
}

/* ---------- Writing ---------- */

const partstat = { yes: 'ACCEPTED', maybe: 'TENTATIVE', no: 'DECLINED' };

function personLine(key, { name, address, answer = '', more = {} }) {
  const params = [
    ...(name ? [`CN=${quoted(name)}`] : []),
    ...(key === 'ATTENDEE'
      ? [
          ...Object.entries({ CUTYPE: 'INDIVIDUAL', ROLE: 'REQ-PARTICIPANT', ...more }).map(
            ([word, value]) => `${word}=${/[:;,]/.test(value) ? quoted(value) : value}`,
          ),
          `PARTSTAT=${partstat[answer] ?? 'NEEDS-ACTION'}`,
          ...(answer ? [] : ['RSVP=TRUE']),
        ]
      : []),
  ];
  const safe = address.replace(/[\p{Cc}\s]/gu, '');
  return `${[key, ...params].join(';')}:${/^[a-z]+:/i.test(safe) ? safe : `mailto:${safe}`}`;
}

/**
 * The lines of an event. `rowStart` is the time of the row for one of its changed events, because
 * "the one of Tuesday" is written with the time that it had.
 */
export function eventLines(event, { zone: here = ownZone(), row = null, stamp = Date.now() } = {}) {
  const zone = event.zone ?? here;
  const day = numberOfDay(event.date);
  const last = event.last ? numberOfDay(event.last) : day;
  const at = (key, itsDay, minutes, about = event) => {
    if (about.allDay) return `${key};VALUE=DATE:${digits(itsDay)}`;
    const place = about.zone ?? here;
    const [whole, rest] = minutes >= 1440 ? [itsDay + 1, minutes - 1440] : [itsDay, minutes];
    return place === 'UTC'
      ? `${key}:${timeText(whole, rest)}Z`
      : `${key};TZID=${place}:${timeText(whole, rest)}`;
  };
  const lines = ['BEGIN:VEVENT', `UID:${event.uid}`, `DTSTAMP:${momentText(stamp)}`];
  lines.push(at('DTSTART', day, event.start));
  lines.push(at('DTEND', event.allDay ? last + 1 : last, event.end));
  if (event.was)
    lines.push(at('RECURRENCE-ID', numberOfDay(event.was), (row ?? event).start, row ?? event));
  if (event.repeat && event.repeat !== 'never') {
    const until =
      event.until &&
      (event.allDay
        ? digits(numberOfDay(event.until))
        : momentText(momentIn(zone, numberOfDay(event.until), event.start)));
    const end = until ? `;UNTIL=${until}` : event.count ? `;COUNT=${event.count}` : '';
    lines.push(`RRULE:${ruleText(event)}${end}`);
  }
  for (const key of event.except ?? []) lines.push(at('EXDATE', numberOfDay(key), event.start));
  for (const key of event.also ?? []) lines.push(at('RDATE', numberOfDay(key), event.start));
  lines.push(`SUMMARY:${escaped(event.title)}`);
  if (event.place) lines.push(`LOCATION:${escaped(event.place)}`);
  if (event.notes) lines.push(`DESCRIPTION:${escaped(event.notes)}`);
  if (event.link) lines.push(`URL:${event.link.replace(/[\p{Cc}\s]/gu, '')}`);
  if (event.sequence) lines.push(`SEQUENCE:${event.sequence}`);
  if (event.organizer) lines.push(personLine('ORGANIZER', event.organizer));
  for (const person of event.people ?? []) lines.push(personLine('ATTENDEE', person));
  // An alarm inside of an answer or an invitation is not the business of others.
  lines.push(...(event.extra ?? []));
  for (const before of event.noAlerts ? [] : alertsOf(event))
    lines.push(
      ...['BEGIN:VALARM', 'ACTION:DISPLAY', `DESCRIPTION:${escaped(event.title)}`],
      ...[`TRIGGER:${lengthText(-before)}`, 'END:VALARM'],
    );
  lines.push('END:VEVENT');
  return lines;
}

/**
 * A whole file. `events` have a `uid` each, and those of one row share it. `method` is for
 * invitations, and `about` has the name and the color of a calendar.
 */
export function writeCalendar(events, { method = '', name = '', color = '', stamp } = {}) {
  const here = ownZone();
  const zones = new Map();
  for (const event of events) {
    const zone = event.zone ?? here;
    if (event.allDay || zone === 'UTC') continue;
    if (!zones.has(zone) || event.date < zones.get(zone)) zones.set(zone, event.date);
  }
  const rows = new Map(events.filter(({ was }) => !was).map((event) => [event.uid, event]));
  const lines = [
    ...['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//Universal OS//Calendar//EN'],
    'CALSCALE:GREGORIAN',
    ...(method ? [`METHOD:${method}`] : []),
    ...(name ? [`X-WR-CALNAME:${escaped(name)}`] : []),
    ...(color ? [`X-APPLE-CALENDAR-COLOR:${color}`] : []),
    ...[...zones].flatMap(([zone, first]) => zoneLines(zone, first)),
    ...events.flatMap((event) =>
      eventLines(event, { zone: here, row: rows.get(event.uid) ?? null, stamp }),
    ),
    'END:VCALENDAR',
  ];
  return `${lines.map(fold).join('\r\n')}\r\n`;
}
