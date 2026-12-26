/**
 * When alarms and timers ring. Plain data and times, so it is tested without a clock.
 *
 * An alarm is { id, time: '07:30', days: [1, 2], label, sound, on, next, snooze }. `next` is the
 * moment it rings, worked out when it is turned on, so one that was missed can be told from one
 * that is still to come. A timer is { id, seconds, label, ends } while it runs, or `left` while it
 * is paused.
 */
const MINUTE = 60_000;
/** Something that should have rung longer ago than this is told, but does not ring any more. */
const LATE = 10 * MINUTE;
export const SNOOZE = 9 * MINUTE;

export const dayNames = [
  'Sunday',
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
];

/** The next moment with this time on one of these days. Without days it is today or tomorrow. */
export function nextRing({ time, days = [] }, from = Date.now()) {
  const [hours, minutes] = time.split(':').map(Number);
  const start = new Date(from);
  for (let more = 0; more <= 7; more++) {
    const day = [start.getFullYear(), start.getMonth(), start.getDate() + more];
    const at = new Date(...day, hours, minutes);
    if (at.getTime() > from && (!days.length || days.includes(at.getDay()))) return at.getTime();
  }
  return null;
}

/** Turns an alarm on or off. */
export const turned = (alarm, on, now = Date.now()) => ({
  ...alarm,
  on,
  next: on ? nextRing(alarm, now) : null,
  snooze: null,
});

const momentOf = (alarm) =>
  alarm.on || alarm.snooze ? (alarm.snooze ?? alarm.next ?? null) : null;

/** The next moment at which something rings, or null. */
export function nextMoment(alarms, timers) {
  const all = [...alarms.map(momentOf), ...timers.map(({ ends }) => ends ?? null)];
  return all.reduce((first, at) => (at && (!first || at < first) ? at : first), null);
}

/**
 * What rings now: { alarms, timers, rings, missed }. The lists are as they are afterwards. An
 * alarm without days is off when it has rung.
 */
export function due(alarms, timers, now = Date.now()) {
  const [rings, missed] = [[], []];
  const tell = (kind, thing, at) => (now - at > LATE ? missed : rings).push({ kind, thing, at });
  const nextAlarms = alarms.map((alarm) => {
    const at = momentOf(alarm);
    if (!at || at > now) return alarm;
    tell('alarm', alarm, at);
    // After a snooze, the usual next time is known already.
    if (alarm.snooze) return { ...alarm, snooze: null };
    return turned(alarm, alarm.days.length > 0, now);
  });
  const nextTimers = timers.filter((timer) => {
    if (!timer.ends || timer.ends > now) return true;
    tell('timer', timer, timer.ends);
    return false;
  });
  return { alarms: nextAlarms, timers: nextTimers, rings, missed };
}

/**
 * A clock that was ahead and is right again leaves moments that are too far away. They come back
 * to where they belong: { alarms, timers }, the same lists when nothing was wrong. An alarm that is
 * nearly due stays as it is, because after a small step back it has just rung.
 */
export function nearer(alarms, timers, now = Date.now()) {
  const fix = (list, change) => {
    const all = list.map(change);
    return all.some((one, i) => one !== list[i]) ? all : list;
  };
  return {
    alarms: fix(alarms, (alarm) => {
      const next = alarm.on && alarm.next ? nextRing(alarm, now) : null;
      const isFar = next && next < alarm.next && next - now > LATE;
      const isLong = alarm.snooze > now + SNOOZE;
      if (!isFar && !isLong) return alarm;
      return {
        ...alarm,
        next: isFar ? next : alarm.next,
        snooze: isLong ? now + SNOOZE : alarm.snooze,
      };
    }),
    timers: fix(timers, (timer) => {
      const last = now + timer.seconds * 1000;
      return timer.ends > last ? { ...timer, ends: last } : timer;
    }),
  };
}

/** After the time zone has changed, 7:30 is another moment. */
export const again = (alarms, now = Date.now()) =>
  alarms.map((alarm) => (alarm.on ? { ...alarm, next: nextRing(alarm, now) } : alarm));

/** "Every day", "Weekdays", "Mon, Wed", or '' for one time. */
export function daysText(days = []) {
  const sorted = [...days].sort((a, b) => a - b);
  const key = sorted.join('');
  if (!key) return '';
  if (key === '0123456') return 'Every day';
  if (key === '12345') return 'Weekdays';
  if (key === '06') return 'Weekends';
  if (sorted.length === 1) return `Every ${dayNames[sorted[0]]}`;
  return sorted.map((day) => dayNames[day].slice(0, 3)).join(', ');
}

/** "in 7 h 20 min", for the moment when an alarm is turned on. */
export function untilText(at, now = Date.now()) {
  const minutes = Math.max(1, Math.ceil((at - now) / MINUTE));
  const [days, hours] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24];
  if (days) return `in ${days} day${days > 1 ? 's' : ''}${hours ? ` ${hours} h` : ''}`;
  if (!hours) return `in ${minutes} min`;
  return `in ${hours} h${minutes % 60 ? ` ${minutes % 60} min` : ''}`;
}

/** Seconds as 5:00 or 1:05:00, rounded up, so that a timer ends when it shows zero. */
export function leftText(milliseconds) {
  const all = Math.max(0, Math.ceil(milliseconds / 1000));
  const two = (number) => String(number).padStart(2, '0');
  const [hours, minutes] = [Math.floor(all / 3600), Math.floor(all / 60) % 60];
  return hours ? `${hours}:${two(minutes)}:${two(all % 60)}` : `${minutes}:${two(all % 60)}`;
}

/** The length of a timer: "5 min", "1 h", "1:30". */
export const lengthText = (seconds) =>
  seconds >= 3600 && seconds % 3600 === 0
    ? `${seconds / 3600} h`
    : seconds % 60 === 0
      ? `${seconds / 60} min`
      : leftText(seconds * 1000);

/** Milliseconds as 0:07.42, for the stopwatch. */
export function watchText(milliseconds) {
  const all = Math.max(0, Math.floor(milliseconds / 10));
  const two = (number) => String(number).padStart(2, '0');
  const seconds = Math.floor(all / 100);
  const [hours, minutes] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60];
  const start = hours ? `${hours}:${two(minutes)}` : String(minutes);
  return `${start}:${two(seconds % 60)}.${two(all % 100)}`;
}

/* ---------- World clock ---------- */

/** Large cities that have the zone of another one: name → zone. */
const more = {
  Abu_Dhabi: 'Asia/Dubai',
  Alexandria: 'Africa/Cairo',
  Ankara: 'Europe/Istanbul',
  Barcelona: 'Europe/Madrid',
  Beijing: 'Asia/Shanghai',
  Bengaluru: 'Asia/Kolkata',
  Boston: 'America/New_York',
  Cape_Town: 'Africa/Johannesburg',
  Dallas: 'America/Chicago',
  Delhi: 'Asia/Kolkata',
  Doha: 'Asia/Qatar',
  Frankfurt: 'Europe/Berlin',
  Geneva: 'Europe/Zurich',
  Giza: 'Africa/Cairo',
  Hamburg: 'Europe/Berlin',
  Hanoi: 'Asia/Ho_Chi_Minh',
  Houston: 'America/Chicago',
  Islamabad: 'Asia/Karachi',
  Jeddah: 'Asia/Riyadh',
  Kuwait_City: 'Asia/Kuwait',
  Lahore: 'Asia/Karachi',
  Las_Vegas: 'America/Los_Angeles',
  Mecca: 'Asia/Riyadh',
  Medina: 'Asia/Riyadh',
  Miami: 'America/New_York',
  Milan: 'Europe/Rome',
  Montreal: 'America/Toronto',
  Mumbai: 'Asia/Kolkata',
  Munich: 'Europe/Berlin',
  Osaka: 'Asia/Tokyo',
  Ottawa: 'America/Toronto',
  Rabat: 'Africa/Casablanca',
  Rio_de_Janeiro: 'America/Sao_Paulo',
  Saint_Petersburg: 'Europe/Moscow',
  San_Francisco: 'America/Los_Angeles',
  Seattle: 'America/Los_Angeles',
  Washington: 'America/New_York',
};

const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Every city of the world clock: { name, zone }. `zones` are the names that the system knows. */
export function clockCities(zones) {
  const own = zones
    .filter((zone) =>
      /^(Africa|America|Asia|Atlantic|Australia|Europe|Indian|Pacific)\//.test(zone),
    )
    .map((zone) => [zone.slice(zone.lastIndexOf('/') + 1), zone]);
  return [...own, ...Object.entries(more)]
    .map(([name, zone]) => ({ name: name.replaceAll('_', ' '), zone }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

/** Names that begin with the words come first. */
export function findCities(cities, words) {
  const wanted = plain(words.trim());
  if (!wanted) return cities;
  const found = cities.filter(({ name, zone }) => plain(`${name} ${zone}`).includes(wanted));
  const isFirst = ({ name }) => plain(name).startsWith(wanted);
  return [...found.filter(isFirst), ...found.filter((city) => !isFirst(city))];
}

/** The time there: hours, minutes and seconds, and how it differs from here. */
export function timeIn(zone, now = new Date()) {
  const partsOf = (timeZone) =>
    Object.fromEntries(
      new Intl.DateTimeFormat('en-US', {
        ...{ timeZone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric' },
        ...{ hour: 'numeric', minute: 'numeric', second: 'numeric' },
      })
        .formatToParts(now)
        .map(({ type, value }) => [type, Number(value)]),
    );
  const [there, here] = [partsOf(zone), partsOf(undefined)];
  const utc = ({ year, month, day, hour, minute }) =>
    Date.UTC(year, month - 1, day, hour, minute) / MINUTE;
  const [ahead, days] = [
    utc(there) - utc(here),
    (Date.UTC(there.year, there.month - 1, there.day) -
      Date.UTC(here.year, here.month - 1, here.day)) /
      86_400_000,
  ];
  const day = days === 0 ? 'Today' : days > 0 ? 'Tomorrow' : 'Yesterday';
  const hours = Math.abs(ahead) / 60;
  const text = `${Math.floor(hours) || !(hours % 1) ? Math.floor(hours) : 0}${hours % 1 ? `:${String(Math.round((hours % 1) * 60)).padStart(2, '0')}` : ''}`;
  const difference = ahead === 0 ? 'Same time' : `${ahead > 0 ? '+' : '−'}${text} h`;
  return { ...there, day, difference };
}
