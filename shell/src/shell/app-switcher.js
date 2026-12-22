import { runAction } from '../core/actions.js';
import { $, $$ } from '../core/dom.js';
import { modifiersOf } from '../core/keys.js';
import { appName, iconFor } from '../data/apps.js';
import { closeWindow, openWindow, windows } from './windows.js';

/**
 * Hold ⌘ and press Tab, or `, to step through open apps, and release to switch. A quick press
 * switches at once, without showing the row. While it shows, Q quits an app and H hides it.
 */
const DELAY = 110;
let order = [];
let index = 0;
let open = false;
let timer;

function render() {
  const size = Math.min(136, (innerWidth - 100) / order.length);
  const panel = $('#switcher');
  panel.style.setProperty('--size', `${size}px`);
  panel.innerHTML = `<i class="spot"></i>${order.map((id) => `<div data-app="${id}">${iconFor(id)}</div>`).join('')}<b></b>`;
  select(index);
}

function select(next) {
  index = (next + order.length) % order.length;
  const panel = $('#switcher');
  if (!panel.firstElementChild) return;
  $('.spot', panel).style.translate = `${index * 100}%`;
  const name = $('b', panel);
  name.textContent = appName(order[index]);
  name.style.left = `calc(20px + var(--size) * ${index + 0.5})`;
}

function show() {
  const panel = $('#switcher');
  panel.getAnimations().forEach((animation) => animation.cancel());
  panel.hidden = false;
}

function close() {
  open = false;
  clearTimeout(timer);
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
  if (windows.has(id)) openWindow(id);
}

function start() {
  order = [...windows].sort((a, b) => b[1].order - a[1].order).map(([id]) => id);
  index = 0;
  open = true;
  render();
  timer = setTimeout(show, DELAY);
}

function onKey(event) {
  const { command, control } = modifiersOf(event);
  const steps =
    (event.code === 'Tab' && command) || (event.code === 'Backquote' && (command || control));
  if (steps && (open || windows.size)) {
    if (!open) start();
    select(index + (event.shiftKey ? -1 : 1));
  } else if (!open) return;
  else if (event.key === 'ArrowRight') select(index + 1);
  else if (event.key === 'ArrowLeft') select(index - 1);
  else if (event.key === 'Escape') close();
  else if (event.code === 'KeyQ') {
    closeWindow(order[index]);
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

export function initAppSwitcher() {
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
