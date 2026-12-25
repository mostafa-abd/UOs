/**
 * Typing goes on where it stopped: a window that comes back to the front, from another desktop or
 * with the keys, gives its last text field the cursor again.
 */
import { layerIsOpen } from './overlays.js';
import { getActive, onWindowsChange, windows } from './windows.js';

const FIELDS =
  'textarea, [contenteditable], input:not([type="checkbox"], [type="radio"], [type="range"])';
/** While another desktop slides in, its windows are hidden first, and those cannot have the cursor. */
const WAIT = 40;
const TRIES = 30;

const last = new WeakMap();
const windowOf = (element) => element?.closest?.('#windows > .window');

let wanted = null;
let timer;

function give(tries = TRIES) {
  clearTimeout(timer);
  const element = windows.get(wanted)?.element;
  const now = document.activeElement;
  // Something else has the cursor by now, such as a search or a field of the same window.
  const isTaken = now !== document.body && windowOf(now) === null;
  if (!element || getActive() !== wanted || isTaken || windowOf(now) === element) return;
  if (layerIsOpen() || document.body.matches('.locked, .overview')) return;
  if (element.hidden) {
    if (tries) timer = setTimeout(give, WAIT, tries - 1);
    return;
  }
  const field = last.get(element);
  if (field?.isConnected && element.contains(field)) field.focus({ preventScroll: true });
  // Or else the letters would go to the window behind.
  else if (windowOf(now)) now.blur();
}

export function initLastField() {
  document.addEventListener('focusin', ({ target }) => {
    const element = windowOf(target);
    if (element && target.matches(FIELDS)) last.set(element, target);
  });
  onWindowsChange((id) => {
    if (id === wanted) return;
    wanted = id;
    if (id) give();
  });
}
