/** Keeps the shell and the real computer in step: sound, display, networks, time and look. */
import { $ } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { limited } from '../core/limited.js';
import { call, onStatus, refreshStatus, status, system } from '../core/system.js';
import { memoryOptions } from '../data/catalog.js';
import { brightnessFrom, FULL, isNight } from '../data/picture.js';
import { applyLiveSettings } from './appearance.js';
import { renderControlCenter } from './control-center.js';
import { renderMenuBar } from './menu-bar.js';
import { notify } from './notifications.js';
import { initPicture } from './picture.js';
import { renderDesktopWidgets } from './widgets.js';
import { renderWindow } from './windows.js';

/** Does something with the computer and shows the reason when it does not work. */
export const attempt = (title, name, ...args) =>
  call(name, ...args).then(
    () => true,
    ({ message }) => (notify('settings', title, message), false),
  );

export const switchWifi = () =>
  attempt('Wi-Fi was not changed', 'wifi.on', !status()?.network?.wifi);
export const switchBluetooth = () =>
  attempt('Bluetooth was not changed', 'bluetooth.on', !status()?.bluetooth?.on);

/* ---------- About ---------- */

let facts = null;
export const knownFacts = () => facts;

/** Asks for the facts about this computer. Free space changes, so panes ask again. */
export async function loadFacts() {
  facts = await call('about').catch(() => facts);
  return facts;
}

/** The size a computer is sold with: a part of the memory never shows up. */
export const memoryOf = ({ memoryKb }) => Math.max(1, Math.round(memoryKb / 1024 ** 2));

/* ---------- Look, keyboard ---------- */

let sentLook = null;

/** Tells the apps on the system whether to be dark. */
function sendLook() {
  if (sentLook === isDark()) return;
  sentLook = isDark();
  call('session.dark', sentLook).catch(() => (sentLook = null));
}

/** On the system, "Auto" follows the time of the day, as there is nothing else to follow. */
function followTime() {
  const { dataset } = document.documentElement;
  const look = isNight(new Date().getHours()) ? 'dark' : 'light';
  if (dataset.theme !== look) dataset.theme = look;
  sendLook();
}

/** Names of keyboard layouts as the system knows them. */
export const layouts = {
  us: 'English',
  ara: 'Arabic',
  fr: 'French',
  de: 'German',
  es: 'Spanish',
  tr: 'Turkish',
  ru: 'Russian',
  it: 'Italian',
  pt: 'Portuguese',
};
const MOST_LAYOUTS = 4;
export const chosenLayouts = () => prefs.layouts ?? ['us'];
const sendLayouts = () =>
  attempt('The keyboard was not changed', 'session.layouts', chosenLayouts());

export function toggleLayout(id) {
  const now = chosenLayouts();
  const next = now.includes(id) ? now.filter((other) => other !== id) : [...now, id];
  if (!next.length) return notify('settings', 'Keyboard', 'One layout has to stay.');
  if (next.length > MOST_LAYOUTS)
    return notify('settings', 'Keyboard', `Up to ${MOST_LAYOUTS} layouts work at the same time.`);
  setPref('layouts', next);
}

/* ---------- Sliders ---------- */

const OWN_CHANGE = 1500;
let touched = 0;
const sendVolume = limited((percent) => call('sound.volume', percent));
const sendBrightness = limited((percent) => call('display.brightness', percent));

function onPref(key, value) {
  if (key === 'theme') sendLook();
  if (key === 'layouts') sendLayouts();
  if (key !== 'volume' && key !== 'brightness') return;
  touched = performance.now();
  const { sound, brightness } = status() ?? {};
  if (key === 'volume' && sound) sendVolume(value);
  if (key === 'brightness' && brightness != null) sendBrightness(Math.min(FULL, value));
}

/** The computer has the last word about its sound and display, unless a slider just moved. */
function onChange({ sound, brightness }) {
  if (performance.now() - touched > OWN_CHANGE) {
    if (sound) prefs.volume = sound.muted ? 0 : Math.min(100, sound.volume);
    if (brightness != null) prefs.brightness = brightnessFrom(brightness, prefs.brightness);
  }
  applyLiveSettings();
  renderMenuBar();
  renderDesktopWidgets();
  // A new drawing would take the slider out of the hand.
  if ($('input[type=range]:active')) return;
  renderWindow('settings');
  renderControlCenter();
}

export function initDevice() {
  if (!system) return;
  onStatus(onChange);
  onPrefChange(onPref);
  initPicture(applyLiveSettings);
  followTime();
  setInterval(followTime, 60_000);
  if (prefs.layouts) sendLayouts();
  loadFacts().then((about) => {
    if (!about) return;
    // The keyboards that were chosen while installing.
    if (about.installed && about.layouts) prefs.layouts ??= about.layouts.split(',');
    // The Store rates its apps for this much memory.
    const memory = memoryOf(about);
    prefs.memory = memoryOptions.findLast((size) => size <= memory) ?? memoryOptions[0];
    renderWindow('settings');
    renderWindow('store');
  });
  if (status()) onChange(status());
  refreshStatus();
}
