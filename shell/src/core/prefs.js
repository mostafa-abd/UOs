/** User preferences, saved in localStorage and observable by the shell. */
const KEY = 'universal-os';

/** The image says when the processor draws everything. With two cores the glass is too much then. */
const isWeak = () =>
  new URLSearchParams(globalThis.location?.search).get('graphics') === 'software' &&
  globalThis.navigator.hardwareConcurrency <= 2;

/** A real computer starts empty. The samples are only for the browser and the test app. */
const samples = (list) => (globalThis.host?.system ? [] : list);

export const defaults = {
  theme: 'auto',
  accent: 'blue',
  /** Used when `accent` is "custom". */
  accentHue: 255,
  accentShade: 75,
  wallpaper: 'dunes',
  glass: 40,
  sidebarGlass: 50,
  windowTint: 0,
  iconStyle: 'default',
  folderColor: 'auto',
  highlight: 'auto',
  dockSize: 52,
  dockMagnify: true,
  dockHide: false,
  dock: null,
  minimizeEffect: 'genie',
  minimizeToIcon: false,
  stageManager: false,
  cornerTopLeft: 'none',
  cornerTopRight: 'none',
  cornerBottomLeft: 'none',
  cornerBottomRight: 'none',
  widgets: ['calendar', 'weather', 'reminders'],
  menuBattery: true,
  menuWifi: true,
  captureKeys: true,
  reduceGlass: isWeak(),
  reduceMotion: false,
  wifi: true,
  bluetooth: true,
  focus: false,
  volume: 60,
  inputVolume: 60,
  brightness: 100,
  /** "evening" is from 7 PM to 6 AM. */
  nightLight: 'off',
  nightWarmth: 50,
  /** In minutes. The lock follows the display, or is "never". */
  screenOff: 10,
  lockAfter: 5,
  powerButton: 'off',
  lidClose: 'sleep',
  leftHanded: false,
  mouseSpeed: 0,
  mouseScroll: 100,
  mouseNatural: false,
  touchpadSpeed: 0,
  touchpadScroll: 100,
  touchpadNatural: true,
  touchpadTap: true,
  isolateWindowsApps: true,
  autoUpdates: true,
  askBeforeAccess: true,
  mode: 'essential',
  memory: 2,
  installed: [],
  /** Installed apps that came from a search in a real store. */
  liveApps: {},
  /** Devices and spaces that are set up, by the names in `ways`. */
  connected: [],
  filesView: 'icons',
  /** Whether Mail shows a message as its sender made it, and not only its text. */
  mailFormatted: false,
  events: [],
  reminders: samples([
    { text: 'Choose a wallpaper', done: true },
    { text: 'Test the Store on a 2 GB computer', done: false },
    { text: 'Write the first release notes', done: false },
  ]),
  notes: samples([
    {
      id: 1,
      text: 'Interface ideas\n\nThe dock shows installed apps from every source.\nThe Store tells the truth before you install.',
    },
    {
      id: 2,
      text: 'Release checklist\n\nMeasure memory on a 2 GB computer.\nTest suspend and resume.',
    },
  ]),
};

export const prefs = { ...structuredClone(defaults), ...read() };
const listeners = [];

function read() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

export function setPref(key, value) {
  prefs[key] = value;
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // Private windows can refuse storage. The session still works without it.
  }
  listeners.forEach((listener) => listener(key, value));
}

export const onPrefChange = (listener) => listeners.push(listener);

export function resetPrefs() {
  try {
    localStorage.removeItem(KEY);
  } catch {
    // Nothing was stored.
  }
  location.reload();
}

export const reducedMotion = () =>
  prefs.reduceMotion || matchMedia('(prefers-reduced-motion: reduce)').matches;

export function isDark() {
  const forced = prefs.theme === 'auto' ? document.documentElement.dataset.theme : prefs.theme;
  return forced ? forced === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
}
