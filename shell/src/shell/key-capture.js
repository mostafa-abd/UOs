import { onPrefChange, prefs } from '../core/prefs.js';

/**
 * As an app, the shell asks for the keys that the system around it would take, such as
 * Alt Tab. Browsers only allow this in full screen and after a press, and a normal web page
 * leaves the keys alone.
 */
async function capture() {
  if (!prefs.captureKeys || document.fullscreenElement) return;
  try {
    await document.documentElement.requestFullscreen();
    await navigator.keyboard.lock();
  } catch {
    // Without them, ⌘` still switches between apps.
  }
}

export function initKeyCapture() {
  if (!globalThis.host) return;
  document.addEventListener('pointerup', capture);
  document.addEventListener('keyup', capture);
  onPrefChange((key) => {
    if (key !== 'captureKeys') return;
    if (prefs.captureKeys) capture();
    else navigator.keyboard.unlock();
  });
}
