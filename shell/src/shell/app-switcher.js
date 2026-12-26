import { runAction } from '../core/actions.js';
import { $, $$ } from '../core/dom.js';
import { modifiersOf } from '../core/keys.js';
import { appName, iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { systemApps } from '../data/system-apps.js';
import { quitApp } from './office-window.js';
import { closePopovers } from './overlays.js';
import { frontApp, onKeyFromSystem, openApps, renewPicture } from './real-windows.js';
import { fillPictures, fillReal, pictureFrame, picturesOf } from './window-pictures.js';
import { wakeApp } from './rest.js';
import { openWindow, ownApps, windows, windowsOf } from './windows.js';

/**
 * Hold ⌘ and press Tab, or `, to step through open apps, and release to switch. A quick press
 * switches at once, without showing the row. While it shows, Q quits an app and H hides it.
 */
const DELAY = 110;
let order = [];
let index = 0;
let open = false;
let timer;
/** Ends when there is a new picture of the app that is left. */
let renewed;

/** The picture is that of the window that was used last. */
const cell = (id) => {
  const all = picturesOf(id);
  const [last] = windowsOf(id);
  const one = all.find((each) => each.id === last) ?? all.at(-1) ?? { id, key: id };
  return `<div data-app="${id}">${pictureFrame(one)}<span class="which">${iconFor(id)}</span></div>`;
};

function render() {
  const size = Math.min(210, (innerWidth - 100) / order.length);
  const panel = $('#switcher');
  panel.style.setProperty('--size', `${size}px`);
  panel.innerHTML = `<i class="spot"></i>${order.map(cell).join('')}<b></b>`;
  if (!panel.hidden) fillPictures(panel);
  select(index);
}

function select(next) {
  index = (next + order.length) % order.length;
  const panel = $('#switcher');
  if (!panel.firstElementChild) return;
  $('.spot', panel).style.translate = `${index * 100}%`;
  const name = $('b', panel);
  name.textContent = appName(order[index]);
  // It is awake before the key is released.
  wakeApp(order[index]);
  name.style.left = `calc(20px + var(--size) * ${index + 0.5})`;
}

function show() {
  const panel = $('#switcher');
  panel.getAnimations().forEach((animation) => animation.cancel());
  panel.hidden = false;
  closePopovers();
  // A quick press never comes here, so it makes no pictures.
  fillPictures(panel);
  const mine = order;
  renewed.then(() => open && order === mine && fillReal(panel));
}

function close() {
  open = false;
  clearTimeout(timer);
  clearTimeout(patience);
  const panel = $('#switcher');
  if (panel.hidden) return;
  panel
    .animate([{ opacity: 1 }, { opacity: 0 }], { duration: 130, easing: 'ease-out' })
    .finished.then(() => (panel.hidden = true))
    .catch(() => {});
}

function pick() {
  const id = order[index];
  close();
  if (windowsOf(id).length || openApps().includes(id)) openWindow(id);
}

function start() {
  const own = ownApps();
  const real = openApps().filter((id) => systemApps[id] || findApp(id));
  order = [...new Set(frontApp() ? [...real, ...own] : [...own, ...real])];
  index = 0;
  open = true;
  renewed = renewPicture();
  render();
  timer = setTimeout(show, DELAY);
}

function onKey(event) {
  const { command, control } = modifiersOf(event);
  const steps =
    (event.code === 'Tab' && command) || (event.code === 'Backquote' && (command || control));
  if (steps && (open || windows.size || openApps().length)) {
    if (!open) start();
    select(index + (event.shiftKey ? -1 : 1));
  } else if (!open) return;
  else if (event.key === 'ArrowRight') select(index + 1);
  else if (event.key === 'ArrowLeft') select(index - 1);
  else if (event.key === 'Escape') close();
  else if (event.code === 'KeyQ') {
    quitApp(order[index]);
    order.splice(index, 1);
    if (!order.length) close();
    else {
      index = Math.min(index, order.length - 1);
      render();
    }
  } else if (event.code === 'KeyH') runAction('window:hide', order[index]);
  else return;
  event.preventDefault();
  event.stopPropagation();
}

/**
 * While a real app has the focus, the compositor passes the keys on. The bridge hears from it when
 * the key is let go, and tells it with "switch-now". Where nobody holds a key, such as with a button
 * of the mouse, it is "switch-later", and the row switches by itself after a moment.
 */
function stepFromSystem(step) {
  if (!open) {
    if (!windows.size && !openApps().length) return;
    start();
  }
  select(index + step);
  clearTimeout(patience);
}
let patience;

export function initAppSwitcher() {
  onKeyFromSystem('next-app', () => stepFromSystem(1));
  onKeyFromSystem('last-app', () => stepFromSystem(-1));
  onKeyFromSystem('switch-now', () => open && pick());
  onKeyFromSystem('switch-later', () => {
    clearTimeout(patience);
    patience = setTimeout(() => open && pick(), 1100);
  });
  const panel = $('#switcher');
  const indexOf = (event) => $$('[data-app]', panel).indexOf(event.target.closest('[data-app]'));
  document.addEventListener('keydown', onKey, true);
  document.addEventListener('keyup', (event) => {
    if (open && ['Alt', 'Meta', 'Control'].includes(event.key)) pick();
  });
  panel.addEventListener('pointermove', (event) => {
    const at = indexOf(event);
    if (open && at >= 0 && at !== index) select(at);
  });
  panel.addEventListener('click', (event) => {
    if (open && indexOf(event) >= 0) pick();
  });
  addEventListener('blur', close);
}
