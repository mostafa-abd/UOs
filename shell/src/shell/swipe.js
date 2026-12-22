import { isSmallScreen } from '../core/dom.js';
import { dragSpaces, dropSpaces } from './windows.js';

/**
 * Two fingers that move sideways on a touchpad pull the next desktop in. It works over the
 * wallpaper, the menu bar and the dock. Inside a window the same movement
 * belongs to what the window shows.
 */
const ENOUGH = 0.3;
const PAUSE = 130;
let moved = 0;
let done = false;
let timer;

function finish() {
  if (!done && moved) dropSpaces(0);
  moved = 0;
  done = false;
}

function onWheel(event) {
  const { deltaX, deltaY, target } = event;
  const sideways = Math.abs(deltaX) > Math.abs(deltaY) && !event.shiftKey;
  if (!moved && !done) {
    const overview = document.body.classList.contains('overview');
    const free = !target.closest('.window, .popover, #layer, #lock, #power');
    if (!sideways || isSmallScreen() || overview || !free) return;
  }
  event.preventDefault();
  // A touchpad keeps sending after the fingers left. That belongs to the same swipe.
  clearTimeout(timer);
  timer = setTimeout(finish, PAUSE);
  if (done || !sideways) return;
  const amount = (deltaX * 1.6) / innerWidth;
  moved += amount;
  dragSpaces(amount);
  if (Math.abs(moved) < ENOUGH) return;
  done = true;
  dropSpaces(Math.sign(moved));
}

export const initSwipe = () => document.addEventListener('wheel', onWheel, { passive: false });
