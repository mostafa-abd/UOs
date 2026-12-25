/** Times on power and on battery, words about a battery, and when it needs a warning. */

/**
 * What `idle.set` takes, in seconds: first for power, then for the battery. 0 or nothing is never.
 * While somebody wants the display to stay on, nothing happens at all.
 */
export function idleTimes(prefs) {
  if (prefs.keepAwake) return [{}, {}];
  const saver = Number(prefs.saverAfter ?? 0) * 60;
  const off = Number(prefs.screenOff) * 60;
  const onBattery = prefs.screenOffBattery === 'half' ? off / 2 : prefs.screenOffBattery * 60;
  const lock = prefs.lockAfter === 'never' ? null : Number(prefs.lockAfter) * 60;
  return [
    { off, lock, saver, sleep: Number(prefs.sleepAfter) * 60 },
    { off: Math.round(onBattery), lock, saver, sleep: Number(prefs.sleepBattery) * 60 },
  ];
}

/** "3 hours 20 minutes" */
export function timeText(minutes) {
  const hours = Math.floor(minutes / 60);
  const rest = Math.round(minutes % 60);
  const count = (number, word) => `${number} ${word}${number === 1 ? '' : 's'}`;
  return [hours && count(hours, 'hour'), (rest || !hours) && count(rest, 'minute')]
    .filter(Boolean)
    .join(' ');
}

/** What a battery can still hold, in words that say what to do. */
export function healthText(percent) {
  if (percent >= 80) return `Good, holds ${percent}% of what it did when it was new`;
  if (percent >= 60) return `Worn, holds ${percent}% of what it did when it was new`;
  return `Weak, holds ${percent}% of what it did when it was new. A new battery would last much longer`;
}

const STEPS = [20, 10, 5];
/** At this charge the computer goes to sleep, or shuts down. */
export const LAST = 3;

/** The warning that a new reading needs, or null: 20, 10, 5, or "last". */
export function warningOf(before, now) {
  if (now?.state !== 'Discharging' || now.charge == null) return null;
  // Right after the start, or after the plug went out, everything before counts as full.
  const from = before?.state === 'Discharging' && before.charge != null ? before.charge : 101;
  if (now.charge <= LAST) return from > LAST ? 'last' : null;
  return STEPS.findLast((step) => now.charge <= step && from > step) ?? null;
}

/* ---------- The last day ---------- */

const HOUR = 3600_000;
const DAY = 24 * HOUR;

/** Adds [time, charge, is charging] when something changed, and forgets what is older. */
export function noteCharge(log, { charge, state }, at) {
  const kept = log.filter(([time]) => time > at - DAY - HOUR);
  const last = kept.at(-1);
  const plugged = state !== 'Discharging' ? 1 : 0;
  if (last?.[1] === charge && last[2] === plugged && at - last[0] < HOUR) return log;
  return [...kept, [at, charge, plugged]];
}

/** 48 bars for the last day: { charge, plugged }, or null when the computer was off. */
export function chartOf(log, at) {
  const bars = [];
  for (let i = 0; i < 48; i++) {
    const end = at - DAY + ((i + 1) * DAY) / 48;
    const [time, charge, plugged] = log.findLast(([when]) => when <= end) ?? [];
    // While the computer is on, there is something new at least every hour.
    const isOff = charge == null || end - time > HOUR + DAY / 48;
    bars.push(isOff ? null : { charge, plugged: Boolean(plugged) });
  }
  return bars;
}
