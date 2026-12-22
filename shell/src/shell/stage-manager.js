import { registerActions } from '../core/actions.js';
import { $, isSmallScreen, on } from '../core/dom.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { iconFor } from '../data/apps.js';
import { currentSpace, isDesktop } from './spaces.js';
import {
  focusWindow,
  getActive,
  onWindowsChange,
  poses,
  repose,
  visibleWindows,
  windows,
} from './windows.js';

/** Stage Manager: one window in the middle, the others wait as thumbnails on the left. */
const WIDTH = 150;
const HEIGHT = 100;
const SLOT = 128;
const LEFT = 26;
const MAX = 5;

let strip = [];
let lastActive = null;

const isOn = () => prefs.stageManager && !isSmallScreen() && isDesktop(currentSpace());

/** The window that comes to the front leaves its slot to the one that was there before. */
export function nextStrip(old, shown, active, previous) {
  const next = old.filter((id) => id !== active && shown.includes(id));
  if (previous && previous !== active && shown.includes(previous) && !next.includes(previous)) {
    const slot = old.indexOf(active);
    next.splice(slot < 0 ? 0 : slot, 0, previous);
  }
  const missing = shown.filter((id) => id !== active && !next.includes(id));
  return [...next, ...missing];
}

const slotTop = (index, count) => {
  const shown = Math.min(count, MAX);
  return innerHeight / 2 - 30 + (index - (shown - 1) / 2) * SLOT;
};

poses.push((id, win, box) => {
  if (!isOn() || win.full || id === getActive()) return null;
  const index = strip.indexOf(id);
  if (index < 0) return null;
  const scale = Math.min(WIDTH / box.width, HEIGHT / box.height);
  const x = LEFT + (box.width * scale) / 2 - box.x - box.width / 2;
  const y = slotTop(index, strip.length) - box.y - box.height / 2;
  return `translate(${x}px, ${y}px) perspective(900px) rotateY(16deg) scale(${scale})`;
});

function update() {
  const on_ = isOn();
  const icons = $('#stage-icons');
  document.body.classList.toggle('stage', on_);
  if (!on_) {
    for (const [, win] of windows) win.element.classList.remove('staged', 'spare');
    icons.innerHTML = '';
    strip = [];
    lastActive = getActive();
    return;
  }
  const active = getActive();
  const shown = visibleWindows().map(([id]) => id);
  strip = nextStrip(strip, shown, active, lastActive);
  lastActive = active;
  for (const id of shown) {
    const win = windows.get(id);
    win.element.classList.toggle('staged', id !== active);
    win.element.classList.toggle('spare', strip.indexOf(id) >= MAX);
    // Leave room for the thumbnails.
    const room = LEFT + WIDTH + 24;
    if (id === active && !win.tile && win.x < room)
      win.x = Math.min(room, Math.max(0, innerWidth - win.width - 12));
  }
  icons.innerHTML = strip
    .slice(0, MAX)
    .map(
      (id, i) =>
        `<button ${on('stage:pick', id)} style="left:${LEFT - 10}px;top:${slotTop(i, strip.length) + 26}px" aria-label="Show ${windows.get(id).element.getAttribute('aria-label')}">${iconFor(id)}</button>`,
    )
    .join('');
  repose();
}

export function initStageManager() {
  registerActions({ 'stage:pick': (id) => focusWindow(id) });
  onWindowsChange(update);
  onPrefChange((key) => {
    if (key !== 'stageManager') return;
    update();
    repose();
  });
}
