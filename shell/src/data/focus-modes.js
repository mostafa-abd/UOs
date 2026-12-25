/** Focus: which modes there are, and which one is on now. Plain data, see shell/focus.js. */

export const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
export const looks = ['moon', 'briefcase', 'bed', 'person', 'book', 'play', 'star', 'sun'];

const first = [
  { id: 'dnd', name: 'Do Not Disturb', look: 'moon' },
  {
    id: 'work',
    name: 'Work',
    look: 'briefcase',
    from: '09:00',
    to: '17:00',
    days: [1, 2, 3, 4, 5],
  },
  {
    id: 'sleep',
    name: 'Sleep',
    look: 'bed',
    from: '22:30',
    to: '07:00',
    days: [0, 1, 2, 3, 4, 5, 6],
  },
];
const plain = {
  apps: [],
  people: [],
  /** Whether messages that an app calls urgent still show. */
  urgent: false,
  /** Whether it turns on by itself at these times. */
  timed: false,
  from: '09:00',
  to: '17:00',
  days: [1, 2, 3, 4, 5],
};

/** Every mode, those of the system first. `changes` is what the user changed: id → parts of it. */
export function modesOf(changes) {
  const own = Object.keys(changes).filter((id) => !first.some((mode) => mode.id === id));
  return [...first, ...own.map((id) => ({ id, name: 'My Focus', look: 'star', isOwn: true }))].map(
    (mode) => ({ ...plain, ...mode, ...changes[mode.id] }),
  );
}

const minutesOf = (text) => {
  const [hours, minutes] = String(text).split(':').map(Number);
  return hours * 60 + minutes || 0;
};
const DAY = 1440;

/** When the time of a mode that runs now is over, or null while it does not run. */
export function endOfTime(mode, now) {
  if (!mode.timed || mode.from === mode.to) return null;
  const [from, to] = [minutesOf(mode.from), minutesOf(mode.to)];
  const at = now.getHours() * 60 + now.getMinutes();
  const length = (to - from + DAY) % DAY;
  // It may have begun yesterday and go on over midnight.
  for (const back of [0, 1]) {
    const since = at - from + back * DAY;
    if (since < 0 || since >= length || !mode.days.includes((now.getDay() - back + 7) % 7))
      continue;
    return new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() - back,
      0,
      from + length,
    ).getTime();
  }
  return null;
}

/**
 * The mode that is on: { mode, why, until }, or null. What the user chose counts before the times,
 * and those before what happens on the screen. `happens` is { sharing, full, game }.
 */
export function focusNow(prefs, happens, now = new Date()) {
  const modes = modesOf(prefs.focusModes);
  const find = (id) => modes.find((mode) => mode.id === id) ?? modes[0];
  if (prefs.focus && (!prefs.focusUntil || prefs.focusUntil > now.getTime()))
    return { mode: find(prefs.focusMode), why: 'you', until: prefs.focusUntil || null };
  for (const mode of modes) {
    const until = endOfTime(mode, now);
    // Turned off by hand, it stays off until its next time.
    if (until && prefs.focusSkipped !== until) return { mode, why: 'time', until };
  }
  const why = ['sharing', 'full', 'game'].find((what) => happens[what] && prefs.focusAuto[what]);
  return why ? { mode: modes[0], why, until: null } : null;
}

/** Whether a message may show although a mode is on. */
export function isAllowed(notice, mode) {
  if (mode.apps.includes(notice.key) || (mode.urgent && notice.urgent)) return true;
  const title = String(notice.title ?? '').toLowerCase();
  return mode.people.some((name) => name && title.includes(name.toLowerCase()));
}

/** For how long, as the menu offers it: [name, when it ends]. */
export function lengths(now = new Date()) {
  const at = (days, hour) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour).getTime();
  return [
    ['For 1 Hour', now.getTime() + 3_600_000],
    ...(now.getHours() < 17 ? [['Until This Evening', at(0, 18)]] : []),
    ['Until Tomorrow Morning', at(now.getHours() < 5 ? 0 : 1, 8)],
  ];
}
