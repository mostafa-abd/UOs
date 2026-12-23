import { onPrefChange, prefs } from '../core/prefs.js';
import { system } from '../core/system.js';

let locked = false;

/**
 * As an app, the shell asks for the keys that the system around it would take, such as
 * Alt Tab. Browsers only allow this in full screen and after a press, and a normal web page
 * leaves the keys alone.
 */
async function capture() {
  if (!prefs.captureKeys || (locked && document.fullscreenElement)) return;
  try {
    if (!document.fullscreenElement) await document.documentElement.requestFullscreen();
    await navigator.keyboard.lock();
    locked = true;
  } catch {
    // Without them, ⌘` still switches between apps.
  }
}

export function initKeyCapture() {
  // On the system itself nothing else takes the keys.
  if (!globalThis.host || system) return;
  document.addEventListener('pointerup', capture);
  document.addEventListener('keyup', capture);
  // Windows no longer sees this pair, so the shell closes the app itself.
  document.addEventListener('keydown', ({ altKey, code }) => {
    if (altKey && code === 'F4') globalThis.host.powerOff();
  });
  onPrefChange((key) => {
    if (key !== 'captureKeys') return;
    if (prefs.captureKeys) return capture();
    navigator.keyboard.unlock();
    locked = false;
  });
}
