/** A flash of the screen instead of a sound, or together with it. */
import { call, system } from '../core/system.js';

/** Where the graphics cannot do it, only the desktop flashes, not what lies above it. */
function flashPage() {
  const light = document.createElement('div');
  light.className = 'flash';
  document.body.append(light);
  light
    .animate([{ opacity: 0 }, { opacity: 0.85 }, { opacity: 0 }], 260)
    .finished.catch(() => {})
    .then(() => light.remove());
}

export async function flash() {
  const isDone = system && (await call('display.flash').catch(() => false));
  if (!isDone) flashPage();
}
