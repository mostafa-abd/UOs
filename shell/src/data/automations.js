/**
 * Automations: saved actions of several steps, with no DOM and no bridge.
 * { id, name, look, color, steps: [{ do, ... }], when: { on, ... } }
 * There is no step that runs a command. A step only does what a person can do on the screen too.
 */

/** Every step: its name, its symbol, and what a new one says. */
export const kinds = {
  app: { name: 'Open an App', icon: 'applications', make: { target: 'files' } },
  file: { name: 'Open a File or Folder', icon: 'documents', make: { target: null } },
  web: { name: 'Open a Website', icon: 'web', make: { target: '' } },
  windows: { name: 'Arrange Windows', icon: 'windows', make: { layout: 'halves' } },
  focus: { name: 'Focus', icon: 'moon', make: { mode: 'dnd', minutes: 0 } },
  volume: { name: 'Volume', icon: 'volume', make: { value: 50 } },
  brightness: { name: 'Brightness', icon: 'sun', make: { value: 80 } },
  look: { name: 'Light or Dark', icon: 'contrast', make: { theme: 'dark' } },
  wifi: { name: 'Wi-Fi', icon: 'wifi', make: { on: false } },
  bluetooth: { name: 'Bluetooth', icon: 'bluetooth', make: { on: false } },
  power: { name: 'Energy', icon: 'power', make: { mode: 'saver' } },
  playlist: { name: 'Play a Playlist', icon: 'note', make: { list: 0, isMixed: false } },
  wait: { name: 'Wait', icon: 'clock', make: { seconds: 5 } },
  say: { name: 'Show a message', icon: 'bubble', make: { text: '' } },
  copy: { name: 'Copy a Text', icon: 'copy', make: { text: '' } },
  pack: { name: 'Compress Files', icon: 'archive', make: { format: 'zip' }, files: true },
  scale: { name: 'Change Size of Pictures', icon: 'pictures', make: { size: 1600 }, files: true },
  rename: {
    name: 'Rename Files',
    icon: 'pen',
    make: { way: 'number', base: '', text: '', where: 'after' },
    files: true,
  },
};

export const layoutNames = {
  halves: 'Two beside each other',
  wideAndThird: 'Two thirds and one third',
  thirds: 'Three beside each other',
  leftAndQuarters: 'One large and two small',
  quarters: 'Four in the corners',
  fill: 'One in the whole space',
};
export const energyNames = { saver: 'Save energy', balanced: 'Balanced', fast: 'Fast' };
export const themeNames = { light: 'Light', dark: 'Dark', other: 'The other one' };
export const sizes = [800, 1200, 1600, 2000, 3000];
export const packNames = { zip: 'ZIP', '7z': '7z', 'tar.gz': 'tar.gz' };
export const LONGEST = 3600;

/** What starts an automation by itself. */
export const starters = {
  hand: 'Only when I start it',
  time: 'At a time',
  login: 'After signing in',
  display: 'When a display is connected',
  network: 'When a Wi-Fi network is joined',
  battery: 'When the battery is low',
};

export const looks =
  'star play moon sun briefcase book bed note heart gear cup desktop documents pictures web power'.split(
    ' ',
  );
export const colors = ['#0a84ff', '#5e5ce6', '#bf5af2', '#ff375f', '#ff9f0a', '#30b158', '#6c7688'];

/* ---------- The list ---------- */

const clean = (name) =>
  String(name ?? '')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 60);
export const newId = (list) => Math.max(0, ...list.map(({ id }) => id)) + 1;

export const make = (list, { name, ...rest } = {}) => ({
  ...{ look: 'star', color: colors[0], steps: [], when: { on: 'hand' } },
  ...structuredClone(rest),
  id: newId(list),
  name: clean(name) || 'New Automation',
});
export const change = (list, id, how) =>
  list.map((one) => (one.id === Number(id) ? { ...one, ...how(one) } : one));
export const renamed = (list, id, name) =>
  change(list, id, (one) => ({ name: clean(name) || one.name }));

export const newStep = (kind) => ({ do: kind, ...kinds[kind].make });
/** Another value for one part of a step. What is not known stays as it was. */
export function withValue(step, field, text) {
  const { [step.do]: kind } = kinds;
  if (!kind || !Object.hasOwn(kind.make, field)) return step;
  return { ...step, [field]: goodValue(kind.make[field], text, field) };
}
const limits = { value: [0, 100], seconds: [1, LONGEST], minutes: [0, 1440], size: [16, 10000] };
function goodValue(example, text, field) {
  if (typeof example === 'boolean') return text === true || text === 'true';
  if (typeof example !== 'number') return text === null ? null : String(text).slice(0, 2000);
  const [least, most] = limits[field] ?? [0, Number.MAX_SAFE_INTEGER];
  return Math.min(most, Math.max(least, Math.round(Number(text)) || least));
}

/** Puts the step at `from` in front of the one that is at `to` now. */
export function movedStep(steps, from, to) {
  const rest = steps.filter((_, at) => at !== from);
  rest.splice(to > from ? to - 1 : to, 0, steps[from]);
  return rest;
}

/** Files are chosen by a person, so such an automation never starts by itself. */
export const needsFiles = ({ steps }) => steps.some((step) => kinds[step.do]?.files);
export const startsAlone = (one) => (needsFiles(one) ? 'hand' : (one.when?.on ?? 'hand'));

/* ---------- What a step says ---------- */

/**
 * What is missing before a step can be done, or ''. `has` knows what is on this computer:
 * { app(id), list(id), focus(id) }.
 */
export function problemOf(step, has) {
  if (!kinds[step.do]) return 'This step was created by a newer version.';
  if (step.do === 'app' && !has.app(step.target)) return 'This app is not installed.';
  if (step.do === 'file' && step.target === null) return 'Choose a file or folder.';
  if (step.do === 'web' && !pageOf(step.target)) return 'Enter the address of a website.';
  if (step.do === 'playlist' && !has.list(step.list)) return 'Choose a playlist.';
  if (step.do === 'focus' && step.mode !== 'off' && !has.focus(step.mode))
    return 'This Focus no longer exists.';
  if (['say', 'copy'].includes(step.do) && !step.text.trim()) return 'Enter a text.';
  if (step.do === 'rename' && !(step.way === 'number' ? step.base : step.text).trim())
    return 'Enter a name or a text.';
  return '';
}

/** Only pages of the web. A name without https:// gets it. */
export function pageOf(text) {
  const typed = String(text ?? '').trim();
  if (!typed) return null;
  try {
    const page = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(typed) ? typed : `https://${typed}`);
    const isPage = /^https?:$/.test(page.protocol) && /\.|^localhost$/.test(page.hostname);
    return isPage ? page.href : null;
  } catch {
    return null;
  }
}

/* ---------- When it starts by itself ---------- */

/** A moment that was missed, such as during sleep, still counts for this long. */
export const LATE = 10 * 60_000;

/** The next moment after `from` that a time names, in milliseconds, or null. */
export function nextMoment({ on, time, days } = {}, from) {
  if (on !== 'time' || !/^\d\d:\d\d$/.test(time ?? '') || !days?.length) return null;
  const [hours, minutes] = time.split(':').map(Number);
  const start = new Date(from);
  for (let ahead = 0; ahead <= 7; ahead += 1) {
    const day = new Date(
      start.getFullYear(),
      start.getMonth(),
      start.getDate() + ahead,
      hours,
      minutes,
    );
    if (day.getTime() > from && days.includes(day.getDay())) return day.getTime();
  }
  return null;
}
/** Those whose time came between two looks at the clock. */
export const dueAt = (list, before, now) =>
  list.filter((one) => {
    if (startsAlone(one) !== 'time') return false;
    const at = nextMoment(one.when, Math.max(before, now - LATE));
    return at !== null && at <= now;
  });

/**
 * Those that something on the computer starts. `before` and `now` are { displays, network,
 * charge, isEmptying }, and a value is null as long as nobody knows it.
 */
export function startedBy(list, before, now) {
  const more = before.displays !== null && now.displays > before.displays;
  const joined = before.network !== null && now.network && now.network !== before.network;
  const isLow = ({ isEmptying, charge }, least) => isEmptying && charge !== null && charge <= least;
  return list.filter((one) => {
    const { when } = one;
    const on = startsAlone(one);
    if (on === 'display') return more;
    if (on === 'network') return Boolean(joined && (!when.name || when.name === now.network));
    if (on !== 'battery' || before.charge === null) return false;
    const least = when.charge ?? 20;
    return isLow(now, least) && !isLow(before, least);
  });
}

/* ---------- A few to begin with ---------- */

const ready = [
  {
    name: 'Work',
    ...{ look: 'briefcase', color: '#0a84ff' },
    steps: [
      { do: 'focus', mode: 'work', minutes: 0 },
      { do: 'app', target: 'calendar' },
      { do: 'app', target: 'notes' },
      { do: 'windows', layout: 'halves' },
    ],
  },
  {
    name: 'Good Night',
    ...{ look: 'moon', color: '#5e5ce6' },
    steps: [
      { do: 'look', theme: 'dark' },
      { do: 'brightness', value: 30 },
      { do: 'volume', value: 20 },
      { do: 'focus', mode: 'sleep', minutes: 0 },
    ],
  },
  {
    name: 'Save the Battery',
    ...{ look: 'power', color: '#30b158' },
    steps: [
      { do: 'brightness', value: 40 },
      { do: 'bluetooth', on: false },
      { do: 'power', mode: 'saver' },
    ],
  },
  {
    name: 'Pictures for E-mail',
    ...{ look: 'pictures', color: '#ff9f0a' },
    steps: [
      { do: 'scale', size: 1600 },
      { do: 'pack', format: 'zip' },
    ],
  },
];

export const firstOnes = () => ready.reduce((list, one) => [...list, make(list, one)], []);
/** The names of the first ones are ours, so they are shown in the language of the desktop. */
export const isOurName = (name) => ready.some((one) => one.name === name);
