/** Times of events in other time zones, with no DOM. A day is a number, see repeats.js. */
const MINUTE = 60_000;
const DAY = 86_400_000;

const formats = new Map();
function formatFor(zone) {
  if (!formats.has(zone))
    formats.set(
      zone,
      new Intl.DateTimeFormat('en-US', {
        ...{ timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric' },
        ...{ day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' },
      }),
    );
  return formats.get(zone);
}

export function isZone(name) {
  try {
    return Boolean(name && formatFor(name));
  } catch {
    return false;
  }
}

/** The time zone of this computer. It can change while the desktop runs. */
export const ownZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** How many minutes a place is ahead of UTC at a moment. */
export function offsetOf(zone, time) {
  const parts = {};
  for (const { type, value } of formatFor(zone).formatToParts(time)) parts[type] = Number(value);
  const there = Date.UTC(
    ...[parts.year, parts.month - 1, parts.day, parts.hour, parts.minute, parts.second],
  );
  return Math.round((there - Math.floor(time / 1000) * 1000) / MINUTE);
}

/** The moment when the clocks of a place show this. An hour that the summer skips comes later. */
export function momentIn(zone, day, minutes) {
  const wanted = day * DAY + minutes * MINUTE;
  if (zone === 'UTC') return wanted;
  const guess = wanted - offsetOf(zone, wanted) * MINUTE;
  const exact = wanted - offsetOf(zone, guess) * MINUTE;
  // In the skipped hour both are possible, and the one before the change is the usual answer.
  return offsetOf(zone, exact) === offsetOf(zone, guess) ? exact : Math.max(guess, exact);
}

/** What the clocks of a place show at a moment: { day, minutes }. */
export function clockIn(zone, time) {
  const there = time + (zone === 'UTC' ? 0 : offsetOf(zone, time)) * MINUTE;
  const day = Math.floor(there / DAY);
  return { day, minutes: Math.floor((there - day * DAY) / MINUTE) };
}

export const between = (from, to, day, minutes) =>
  from === to ? { day, minutes } : clockIn(to, momentIn(from, day, minutes));
