/** Time in front of the screen, without a page: the days of a week, and limits for children. */

/** As many days as the keeper keeps, see family.rs. */
export const KEPT_DAYS = 28;
/** Nobody looks at one window for longer without touching anything. The computer was left alone. */
const LONGEST = 2 * 3600;

const two = (number) => String(number).padStart(2, '0');
const keyOf = (date) => `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;

/** The keys of the last days, today at the end. */
export const lastDays = (today = new Date(), count = 7) =>
  Array.from({ length: count }, (_, i) =>
    keyOf(new Date(today.getFullYear(), today.getMonth(), today.getDate() - count + 1 + i)),
  );

/** Adds seconds of an app to { day: { app: seconds } }, and forgets what is too old. */
export function addTime(days, day, app, seconds) {
  const time = Math.min(Math.round(seconds), LONGEST);
  if (time <= 0) return days;
  const next = { ...days, [day]: { ...days[day], [app]: (days[day]?.[app] ?? 0) + time } };
  // Today stays, also when the clock went back and all others seem to be later.
  const others = Object.keys(next).filter((key) => key !== day);
  const kept = [...others.sort().slice(1 - KEPT_DAYS), day];
  return Object.fromEntries(kept.map((key) => [key, next[key]]));
}

export const totalOf = (apps = {}) => Object.values(apps).reduce((sum, time) => sum + time, 0);

/** The apps of some days together, the most used one first: [[id, seconds], …]. */
export function mostUsed(list, most = 6) {
  const sum = {};
  for (const apps of list)
    for (const [id, time] of Object.entries(apps ?? {})) sum[id] = (sum[id] ?? 0) + time;
  return Object.entries(sum)
    .sort((a, b) => b[1] - a[1])
    .slice(0, most);
}

/** Such as "1 h 20 min". */
export function lengthText(minutes) {
  const whole = Math.round(minutes);
  const [hours, rest] = [Math.floor(whole / 60), whole % 60];
  if (!hours) return `${rest} min`;
  return rest ? `${hours} h ${rest} min` : `${hours} h`;
}

/* ---------- Limits ---------- */

/** What has no app of its own on Flathub. The bridge refuses these, see family.rs. */
export const kinds = {
  browser: ['Web and web apps', 'Brave and everything that opens in it'],
  android: ['Android apps', ''],
  wine: ['Windows programs', ''],
  terminal: ['Terminal', 'With it, many settings of this account can be changed'],
};

export const dayLimits = [30, 60, 90, 120, 180, 240, 360].map((minutes) => [
  minutes,
  lengthText(minutes),
]);
export const appLimits = [15, 30, 60, 120].map((minutes) => [
  minutes,
  `${lengthText(minutes)} a day`,
]);

/** "https://www.Example.com/page" stands for example.com. Returns the good ones and the bad ones. */
export function sitesIn(text) {
  const good = new Set();
  const bad = [];
  for (const word of text.split(/[\s,;]+/).filter(Boolean)) {
    const url = URL.parse(word.includes('://') ? word : `https://${word}`);
    const name = url?.hostname.replace(/^www\./, '') ?? '';
    if (/^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z0-9-]{2,}$/.test(name)) good.add(name);
    else bad.push(word);
  }
  return { good: [...good].sort(), bad };
}

/** Whether the user has to hear about it now: 10, 5 and 1 minutes before the end. */
const MOMENTS = [10, 5, 1];
export const isTimeToWarn = (left, before) =>
  left !== null && left > 0 && MOMENTS.some((at) => left <= at && (before === null || before > at));

/**
 * The apps whose time has just ended, each once. `warned` is a set that is kept between the calls.
 * On the next day, or with a higher limit, an app has time again and is told again.
 */
export function usedUp(apps, warned) {
  const isOver = ({ limit, used }) => Boolean(limit) && used >= limit;
  for (const id of warned) if (!apps[id] || !isOver(apps[id])) warned.delete(id);
  const fresh = Object.keys(apps).filter((id) => isOver(apps[id]) && !warned.has(id));
  fresh.forEach((id) => warned.add(id));
  return fresh;
}
