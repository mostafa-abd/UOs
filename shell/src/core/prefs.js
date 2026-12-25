/** User preferences, saved in localStorage and observable by the shell. */
import { pictureDefaults } from '../data/picture.js';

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
  /** In minutes. 0 keeps it. The next one comes from "all" of ours, or a folder of the user. */
  wallpaperEvery: 0,
  wallpaperFrom: 'all',
  wallpaperLast: 0,
  /** When "auto" is dark: "evening" is from 7 PM to 6 AM, "sun" from sunset, "own" from its times. */
  lookWhen: 'evening',
  lookFrom: '19:00',
  lookTo: '06:00',
  /** In minutes, 0 for never. The names are those in shell/saver.js. */
  saverAfter: 0,
  saver: 'clock',
  saverClock: true,
  saverLocks: false,
  /** What can be read on the locked screen. */
  lockNote: '',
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
  /** Files and folders beside the Trash. null means the first ones, see data/dock-items.js. */
  dockFiles: null,
  /** Developers have the terminal in the dock, until they take it out. */
  dockTerminal: true,
  /** Places of the icons for each size of the screen, see shell/desktop.js. */
  desktopPlaces: {},
  desktopSort: 'none',
  desktopSnap: true,
  desktopIconSize: 62,
  desktopDisks: true,
  /** Where windows were when they closed, by app: { x, y, width, height, tile } or { fill }. */
  windowPlaces: {},
  clipboardHistory: true,
  /** Signs that were used last in each tab of the emoji panel, and the colour of the skin, 0 to 5. */
  recentSigns: {},
  skinTone: 0,
  /** Lines under wrong words in our apps. */
  spelling: true,
  /** Short words that turn into longer ones, in our apps and, if wanted, in all. */
  replaceText: true,
  replaceEverywhere: false,
  replacements: [{ from: 'omw', to: 'on my way' }],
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
  menuInput: true,
  /** The monitor in the menu bar. The names are the ones in data/monitor.js. */
  monitor: false,
  monitorShows: ['processor', 'memory', 'network'],
  monitorOrder: [],
  monitorStyle: 'number',
  monitorEvery: 2,
  captureKeys: true,
  reduceGlass: isWeak(),
  reduceMotion: false,
  wifi: true,
  bluetooth: true,
  focus: false,
  /** The mode that `focus` turns on, and until when: a time, or 0. See data/focus-modes.js. */
  focusMode: 'dnd',
  focusUntil: 0,
  /** What the user changed, by mode, and the end of the time that was turned off by hand. */
  focusModes: {},
  focusSkipped: 0,
  focusAuto: { sharing: true, full: false, game: true },
  /** Banners of messages: where, how large, on what ground, and for how many seconds (0: until closed). */
  notices: true,
  noticePlace: 'center',
  noticeSize: 'medium',
  noticeLook: 'glass',
  noticeColor: '#0a4fb4',
  /** How much of what is behind can be seen, in percent. */
  noticeClear: 40,
  noticeSeconds: 5,
  noticeSound: true,
  noticeLocked: true,
  /** By app: "quiet" or "off". See shell/notice-rules.js. */
  noticeApps: {},
  /** The names of the apps that sent something. */
  noticeSeen: {},
  /** Pictures and recordings of the screen. */
  captureTo: 'desktop',
  captureTimer: 0,
  capturePointer: false,
  captureMicrophone: false,
  captureSound: true,
  captureSmall: true,
  captureClick: true,
  captureMode: 'screen',
  captureArea: null,
  volume: 60,
  inputVolume: 60,
  brightness: 100,
  /** "evening" is from 7 PM to 6 AM. */
  nightLight: 'off',
  nightWarmth: 50,
  ...pictureDefaults,
  /** "best", "balanced" or "save", as it was chosen last in Displays. */
  quality: null,
  /** What Drivers has said already. See newsOf in data/drivers.js. */
  driversTold: [],
  /** In minutes. The lock follows the display, or is "never". */
  screenOff: 10,
  /** The display stays on until the user turns this off. */
  keepAwake: false,
  /** The tiles of Control Center, see shell/control-tiles.js. null means the first ones. */
  controls: null,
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
  /** Changed shortcuts: id → keys. An empty list turns one off. See data/shortcuts.js. */
  shortcuts: {},
  /** { id, name, keys, kind: 'app' | 'file' | 'web', target } */
  ownShortcuts: [],
  /** What extra buttons of the mouse do, by the names in data/input-actions.js. */
  mouseButtons: {},
  /** Keys with another meaning: code → code, "off", "switch" or "do:<action>". */
  keyRemap: {},
  /** "windows", "mac", or "apple" for a keyboard of Apple in Mac style. */
  keyStyle: 'windows',
  /** In milliseconds, and in letters per second. */
  keyDelay: 500,
  keyRate: 25,
  isolateWindowsApps: true,
  autoUpdates: true,
  askBeforeAccess: true,
  mode: 'essential',
  memory: 2,
  installed: [],
  /** Installed apps that came from a search in a real store. */
  liveApps: {},
  /** Apps with a heart in the Store, by their id. */
  favourites: {},
  /** Whether the user said that this Android is registered with Google. */
  playRegistered: false,
  /** Devices and spaces that are set up, by the names in `ways`. */
  connected: [],
  filesView: 'icons',
  /** Whether Mail shows a message as its sender made it, and not only its text. */
  mailFormatted: false,
  editorWrap: true,
  editorSize: 14,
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

let isSaved = true;
let onFailure = () => {};
/** Hears once when a change could not be saved, and again only after one was. */
export const onSaveFailure = (listener) => (onFailure = listener);

export function setPref(key, value) {
  prefs[key] = value;
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
    isSaved = true;
  } catch {
    // The disk can be full, and private windows can refuse storage. The session works without it.
    if (isSaved) setTimeout(onFailure);
    isSaved = false;
  }
  listeners.forEach((listener) => listener(key, value));
}

export const onPrefChange = (listener) => listeners.push(listener);

/** What the user made or installed. It is saved with the settings, but it is none. */
const CONTENT = [
  'notes',
  'reminders',
  'events',
  'installed',
  'liveApps',
  'connected',
  'favourites',
  'playRegistered',
];

/** Puts back the settings and nothing else. */
export function resetPrefs() {
  const kept = CONTENT.filter((key) => key in prefs).map((key) => [key, prefs[key]]);
  try {
    localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(kept)));
  } catch {
    // Better all stays as it was than that notes are lost.
  }
  location.reload();
}

export const reducedMotion = () =>
  prefs.reduceMotion || matchMedia('(prefers-reduced-motion: reduce)').matches;

export function isDark() {
  const forced = prefs.theme === 'auto' ? document.documentElement.dataset.theme : prefs.theme;
  return forced ? forced === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
}
