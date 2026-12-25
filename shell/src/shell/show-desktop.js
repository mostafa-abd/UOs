import { registerActions } from '../core/actions.js';
import { isSmallScreen } from '../core/dom.js';
import { realWindows } from './real-windows.js';
import {
  focusWindow,
  getActive,
  onWindowsChange,
  poses,
  repose,
  visibleWindows,
} from './windows.js';

/** Show Desktop: every window slides past the nearest edge and leaves a thin slice. */
const SLICE = 14;
let shown = false;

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

function setShown(value) {
  if (shown === value) return;
  // The keys belong to what can be seen: the desktop, and then the window that was in front.
  if (value && getActive()) focusWindow(null);
  shown = value;
  document.body.classList.toggle('desktop-shown', shown);
  repose();
  if (!shown && !getActive() && visibleWindows().length) focusWindow(visibleWindows()[0][0]);
}

/** Mission Control needs the windows on the screen. */
export const returnWindows = () => setShown(false);

export function toggleDesktop() {
  if (document.body.classList.contains('overview')) return;
  if (!shown && (isSmallScreen() || !(visibleWindows().length + realWindows().length))) return;
  setShown(!shown);
}

export function initShowDesktop() {
  registerActions({ 'desktop:show': toggleDesktop });
  onWindowsChange(() => setShown(false));
  // The slices bring the windows back. They must not press what is under them.
  document.addEventListener(
    'pointerdown',
    (event) => {
      const slice = event.target.closest('#windows > .window');
      if (!shown || !slice) return;
      event.stopPropagation();
      setShown(false);
      focusWindow(slice.dataset.window);
    },
    true,
  );
}
