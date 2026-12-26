import { registerActions } from '../core/actions.js';
import { isSmallScreen } from '../core/dom.js';
import { clearApps, frontApp, realWindows, returnApps } from './real-windows.js';
import { currentSpace, isDesktop, spaceIndex } from './spaces.js';
import {
  focusWindow,
  getActive,
  nearestDesktop,
  onWindowsChange,
  poses,
  repose,
  switchSpace,
  visibleWindows,
} from './windows.js';

/**
 * Show Desktop: every window of the shell slides past the nearest edge and leaves a thin slice.
 * Windows of real apps go behind the shell, see real-windows.js.
 */
const SLICE = 14;
let shown = false;
/** True while the windows change only because of this. */
let changing = false;
/** The window of the shell that had the keys, or null. */
let front = null;
/** The full screen space that was left for the desktop, or null. */
let origin = null;

export const desktopIsShown = () => shown;

poses.push((_id, win, box) => {
  if (!shown || win.full) return null;
  const dx = box.x + box.width / 2 - innerWidth / 2;
  const dy = box.y + box.height / 2 - innerHeight / 2;
  // Mostly sideways: up is the menu bar and down is the dock.
  if (Math.abs(dy) / innerHeight > (Math.abs(dx) / innerWidth) * 2.4 && dy < 0)
    return `translate(0px, ${-box.y - box.height + SLICE}px)`;
  const x = dx < 0 ? -box.x - box.width + SLICE : innerWidth - box.x - SLICE;
  return `translate(${x}px, 0px)`;
});

function clear() {
  front = frontApp() ? null : getActive();
  shown = changing = true;
  document.body.classList.add('desktop-shown');
  // A window in full screen has a space of its own, so the way to the desktop leads out of it.
  origin = isDesktop(currentSpace()) ? null : currentSpace();
  if (origin) switchSpace(nearestDesktop(), null);
  // The keys belong to what can be seen: the desktop, and then the window that was in front.
  else if (getActive()) focusWindow(null);
  clearApps();
  changing = false;
  repose();
}

/**
 * Brings all windows back. Without `first` the one in front is the same as before. An app's id
 * brings that app to the front, and null leaves the shell there, for what comes next.
 */
export function returnWindows(first) {
  if (!shown) return;
  shown = false;
  document.body.classList.remove('desktop-shown');
  const goal = first === undefined && spaceIndex(origin) >= 0 ? origin : null;
  const mine = front;
  const done = returnApps(goal ? null : first);
  repose();
  if (goal) return switchSpace(goal, mine ?? undefined);
  if (!mine || first) return;
  done.then(() => {
    const isFree = !shown && !getActive() && !frontApp();
    if (isFree && visibleWindows().some(([id]) => id === mine)) focusWindow(mine);
  });
}

export function toggleDesktop() {
  if (document.body.matches('.overview, .locked')) return;
  if (shown) return returnWindows();
  if (!isSmallScreen() && visibleWindows().length + realWindows().length) clear();
}

export function initShowDesktop() {
  registerActions({ 'desktop:show': toggleDesktop });
  let space = currentSpace();
  onWindowsChange((id) => {
    const moved = space !== currentSpace();
    space = currentSpace();
    if (!changing) returnWindows(id || moved ? null : undefined);
  });
  // The slices bring the windows back. They must not press what is under them.
  document.addEventListener(
    'pointerdown',
    (event) => {
      const slice = event.target.closest('#windows > .window');
      if (!shown || !slice) return;
      event.stopPropagation();
      returnWindows(null);
      focusWindow(slice.dataset.window);
    },
    true,
  );
}
