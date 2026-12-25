/** Time zones as the files of calendars write them (VTIMEZONE), with no DOM. */
import { isZone, momentIn, offsetOf, ownZone } from '../core/event-zones.js';
import { keyOfDay, numberOfDay, weekdayOf } from '../core/repeats.js';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const WEEKDAYS = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];

/** The names that Windows and Outlook use, after the table of Unicode. */
const WINDOWS = {
  'AUS Eastern Standard Time': 'Australia/Sydney',
  'Alaskan Standard Time': 'America/Anchorage',
  'Arab Standard Time': 'Asia/Riyadh',
  'Arabian Standard Time': 'Asia/Dubai',
  'Arabic Standard Time': 'Asia/Baghdad',
  'Argentina Standard Time': 'America/Argentina/Buenos_Aires',
  'Atlantic Standard Time': 'America/Halifax',
  'Bangladesh Standard Time': 'Asia/Dhaka',
  'Canada Central Standard Time': 'America/Regina',
  'Central America Standard Time': 'America/Guatemala',
  'Central Asia Standard Time': 'Asia/Almaty',
  'Central Europe Standard Time': 'Europe/Budapest',
  'Central European Standard Time': 'Europe/Warsaw',
  'Central Standard Time': 'America/Chicago',
  'Central Standard Time (Mexico)': 'America/Mexico_City',
  'China Standard Time': 'Asia/Shanghai',
  'E. Africa Standard Time': 'Africa/Nairobi',
  'E. Australia Standard Time': 'Australia/Brisbane',
  'E. South America Standard Time': 'America/Sao_Paulo',
  'Eastern Standard Time': 'America/New_York',
  'Egypt Standard Time': 'Africa/Cairo',
  'FLE Standard Time': 'Europe/Kyiv',
  'GMT Standard Time': 'Europe/London',
  'GTB Standard Time': 'Europe/Bucharest',
  'Greenwich Standard Time': 'Atlantic/Reykjavik',
  'Hawaiian Standard Time': 'Pacific/Honolulu',
  'India Standard Time': 'Asia/Kolkata',
  'Iran Standard Time': 'Asia/Tehran',
  'Israel Standard Time': 'Asia/Jerusalem',
  'Jordan Standard Time': 'Asia/Amman',
  'Korea Standard Time': 'Asia/Seoul',
  'Libya Standard Time': 'Africa/Tripoli',
  'Middle East Standard Time': 'Asia/Beirut',
  'Morocco Standard Time': 'Africa/Casablanca',
  'Mountain Standard Time': 'America/Denver',
  'Nepal Standard Time': 'Asia/Kathmandu',
  'New Zealand Standard Time': 'Pacific/Auckland',
  'Pacific SA Standard Time': 'America/Santiago',
  'Pacific Standard Time': 'America/Los_Angeles',
  'Pakistan Standard Time': 'Asia/Karachi',
  'Romance Standard Time': 'Europe/Paris',
  'Russian Standard Time': 'Europe/Moscow',
  'SA Pacific Standard Time': 'America/Bogota',
  'SE Asia Standard Time': 'Asia/Bangkok',
  'Singapore Standard Time': 'Asia/Singapore',
  'South Africa Standard Time': 'Africa/Johannesburg',
  'Sri Lanka Standard Time': 'Asia/Colombo',
  'Sudan Standard Time': 'Africa/Khartoum',
  'Syria Standard Time': 'Asia/Damascus',
  'Taipei Standard Time': 'Asia/Taipei',
  'Tokyo Standard Time': 'Asia/Tokyo',
  'Turkey Standard Time': 'Europe/Istanbul',
  'US Mountain Standard Time': 'America/Phoenix',
  UTC: 'UTC',
  'W. Australia Standard Time': 'Australia/Perth',
  'W. Central Africa Standard Time': 'Africa/Lagos',
  'W. Europe Standard Time': 'Europe/Berlin',
  'West Asia Standard Time': 'Asia/Tashkent',
};

/** "+0530" in minutes. */
const minutesOf = (text = '') => {
  const [, sign, hours, minutes] = /^([+-])(\d\d)(\d\d)/.exec(text) ?? [];
  return hours ? (sign === '-' ? -1 : 1) * (Number(hours) * 60 + Number(minutes)) : null;
};

/**
 * Finds the time zone behind a name of a file. `lines` are those of its VTIMEZONE: when nobody knows
 * the name, a place whose clocks change in the same way is as good.
 */
export function zoneNamed(name, lines = []) {
  if (isZone(name)) return name;
  if (WINDOWS[name]) return WINDOWS[name];
  // Such as "/freeassociation.sourceforge.net/Europe/Berlin".
  const parts = name.split('/').filter(Boolean);
  for (const length of [3, 2]) {
    const end = parts.slice(-length).join('/');
    if (parts.length >= length && isZone(end)) return end;
  }
  const field = (key) => lines.find((line) => line.startsWith(`${key}:`))?.slice(key.length + 1);
  const place = field('X-LIC-LOCATION');
  if (isZone(place)) return place;
  const times = { STANDARD: null, DAYLIGHT: null };
  const months = {};
  let inside = null;
  for (const line of lines) {
    if (/^BEGIN:(STANDARD|DAYLIGHT)$/.test(line)) inside = line.slice(6);
    else if (inside && line.startsWith('TZOFFSETTO:')) times[inside] = minutesOf(line.slice(11));
    else if (inside && /BYMONTH=\d+/.test(line)) months[inside] = /BYMONTH=(\d+)/.exec(line)[1];
  }
  const { STANDARD: usual, DAYLIGHT: summer } = times;
  if (usual == null && summer == null) return null;
  const isNorth = Number(months.DAYLIGHT ?? 3) < Number(months.STANDARD ?? 10);
  const [january, july] = isNorth ? [usual, summer ?? usual] : [summer ?? usual, usual];
  const year = new Date().getUTCFullYear();
  const fits = (zone) =>
    offsetOf(zone, Date.UTC(year, 0, 5)) === january &&
    offsetOf(zone, Date.UTC(year, 6, 5)) === july;
  return [ownZone(), ...Object.values(WINDOWS)].find(fits) ?? null;
}

/* ---------- Writing ---------- */

const two = (number) => String(number).padStart(2, '0');
const offsetText = (minutes) => {
  const size = Math.abs(minutes);
  return `${minutes < 0 ? '-' : '+'}${two(Math.floor(size / 60))}${two(size % 60)}`;
};

/** The moments in a year at which the clocks change: [{ time, from, to }]. */
function changesIn(zone, year) {
  const changes = [];
  let time = Date.UTC(year, 0, 1);
  const end = Date.UTC(year + 1, 0, 1);
  let now = offsetOf(zone, time);
  for (; time < end; time += 7 * DAY) {
    const later = Math.min(time + 7 * DAY, end);
    const next = offsetOf(zone, later);
    if (next === now) continue;
    let [low, high] = [time, later];
    while (high - low > 60_000) {
      const middle = Math.floor((low + high) / 2 / 60_000) * 60_000;
      if (offsetOf(zone, middle) === now) low = middle;
      else high = middle;
    }
    changes.push({ time: high, from: now, to: next });
    now = next;
  }
  return changes;
}

/** How a change is written: the clock before it, and "the last Sunday in March". */
function shapeOf({ time, from }) {
  const there = time + from * 60_000;
  const day = Math.floor(there / DAY);
  const [, month, date] = keyOfDay(day).split('-').map(Number);
  const [year] = keyOfDay(day).split('-').map(Number);
  const isLast = date + 7 > new Date(Date.UTC(year, month, 0)).getUTCDate();
  const minutes = Math.floor((there - day * DAY) / 60_000);
  return {
    start: `${keyOfDay(day).replaceAll('-', '')}T${two(Math.floor(minutes / 60))}${two(minutes % 60)}00`,
    clock: minutes,
    month,
    weekday: WEEKDAYS[weekdayOf(day)],
    at: isLast ? -1 : Math.ceil(date / 7),
    nth: Math.ceil(date / 7),
  };
}

const observance = (kind, start, from, to, rule = '') => [
  `BEGIN:${kind}`,
  `DTSTART:${start}`,
  ...(rule ? [`RRULE:${rule}`] : []),
  `TZOFFSETFROM:${offsetText(from)}`,
  `TZOFFSETTO:${offsetText(to)}`,
  `END:${kind}`,
];

/** The lines of a VTIMEZONE that is right from the year of the first event on. */
export function zoneLines(zone, firstDay) {
  const year = Number(firstDay.slice(0, 4)) - 1;
  const years = [0, 1, 2, 3, 4].map((more) => changesIn(zone, year + more));
  const lines = ['BEGIN:VTIMEZONE', `TZID:${zone}`];
  const kindOf = ({ from, to }) => (to > from ? 'DAYLIGHT' : 'STANDARD');
  if (!years.some((changes) => changes.length)) {
    const offset = offsetOf(zone, momentIn(zone, numberOfDay(firstDay), 0));
    lines.push(...observance('STANDARD', '19700101T000000', offset, offset));
  } else {
    const shapes = years.map((changes) => changes.map(shapeOf));
    const isRow = (at) => {
      const all = shapes.map((list) => list[at]);
      const same = (key) => all.every((shape) => shape && shape[key] === all[0][key]);
      if (!same('month') || !same('weekday') || !same('clock')) return null;
      return same('nth') ? all[0].nth : same('at') ? all[0].at : null;
    };
    const rows = years[0].map((_, at) => isRow(at));
    if (rows.length === 2 && rows.every(Boolean) && years.every((list) => list.length === 2))
      years[0].forEach((change, at) => {
        const { start, month, weekday } = shapes[0][at];
        const rule = `FREQ=YEARLY;BYMONTH=${month};BYDAY=${rows[at]}${weekday}`;
        lines.push(...observance(kindOf(change), start, change.from, change.to, rule));
      });
    else {
      // The clocks of this place follow no simple rule, so each change stands for itself.
      const all = Array.from({ length: 12 }, (_, more) => changesIn(zone, year + more)).flat();
      const [first] = all;
      lines.push(...observance('STANDARD', '19700101T000000', first.from, first.from));
      for (const change of all)
        lines.push(...observance(kindOf(change), shapeOf(change).start, change.from, change.to));
    }
  }
  lines.push('END:VTIMEZONE');
  return lines;
}
