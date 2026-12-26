/** What opens by itself after signing in, and when the computer ends its day. */

/** Seconds that an app can wait, so that not everything comes at once. */
export const delays = [
  [0, 'Immediately'],
  [15, 'After 15 seconds'],
  [30, 'After 30 seconds'],
  [60, 'After 1 minute'],
  [300, 'After 5 minutes'],
];

export const dayNames = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
export const everyDay = [0, 1, 2, 3, 4, 5, 6];

export const startsAlone = (list, id) => list.some((one) => one.id === id && one.on);

/** Adds an app that is not in the list, and turns one that is there on or off. */
export function toggleStart(list, id, on = !startsAlone(list, id)) {
  if (!list.some((one) => one.id === id)) return on ? [...list, { id, delay: 0, on }] : list;
  return list.map((one) => (one.id === id ? { ...one, on } : one));
}

/**
 * What to open now: [{ id, delay }] with the chosen apps first, and then those that were open last.
 * `exists` says which apps are still there.
 */
export function openingOf({ startApps, reopenApps, lastApps }, exists) {
  const own = startApps.filter(({ id, on }) => on && exists(id));
  const known = new Set(startApps.map(({ id }) => id));
  const again = reopenApps ? lastApps.filter((id) => !known.has(id) && exists(id)) : [];
  return [...own.map(({ id, delay }) => ({ id, delay })), ...again.map((id) => ({ id, delay: 0 }))];
}

/* ---------- The end of the day ---------- */

export const endings = [
  ['off', 'Shut down'],
  ['restart', 'Restart'],
  ['sleep', 'Sleep'],
];

export const endingText = {
  off: ['The computer shuts down in one minute', 'Save your work now.'],
  restart: ['The computer restarts in one minute', 'Save your work now.'],
  sleep: ['The computer goes to sleep in one minute', 'Everything stays open.'],
};

/** True in the minute before the plan. `now` is a date. */
export function isTime(plan, now) {
  if (!plan?.on || !plan.days.length) return false;
  const soon = new Date(now.getTime() + 60_000);
  const time = `${String(soon.getHours()).padStart(2, '0')}:${String(soon.getMinutes()).padStart(2, '0')}`;
  return plan.time === time && plan.days.includes(soon.getDay());
}

/** Timers stand still while the computer sleeps, so an end can come much later than it was told. */
const LATE = 30_000;
export const isTooLate = (due, now) => now - due > LATE;
