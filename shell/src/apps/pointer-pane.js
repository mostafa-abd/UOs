/** Mouse & Touchpad. The compositor does what is chosen here, for all apps. */
import { onPrefChange, prefs } from '../core/prefs.js';
import { limited } from '../core/limited.js';
import { call, system } from '../core/system.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { mouseButtonsPart } from './mouse-buttons.js';
import { group, heading, intro, slider, toggle } from './settings-rows.js';

/** The prototype shows everything. */
let connected = { touchpad: !system };

const deviceRows = (device) => [
  slider(`${device}Speed`, 'Pointer speed', 'Slow', 'Fast', -100),
  slider(`${device}Scroll`, 'Scroll speed', 'Slow', 'Fast', 25, 300),
  toggle(`${device}Natural`, 'Natural scrolling', 'The page follows your fingers'),
];

export function pointerPane() {
  return (
    intro('pointer', 'How the pointer moves, scrolls and clicks in every app.') +
    group(toggle('leftHanded', 'Swap the left and the right button', 'For the left hand')) +
    heading('Mouse') +
    group(...deviceRows('mouse')) +
    mouseButtonsPart() +
    (connected.touchpad
      ? heading('Touchpad') +
        group(
          ...deviceRows('touchpad'),
          toggle('touchpadTap', 'Tap to click', 'Tap with two fingers for a right click'),
        )
      : '')
  );
}

const device = (name) => ({
  speed: Math.round(prefs[`${name}Speed`]),
  scroll: Math.round(prefs[`${name}Scroll`]),
  natural: Boolean(prefs[`${name}Natural`]),
});

/** Waits a little, because the compositor reads all its settings again each time. */
const send = limited(
  () =>
    call('pointer.set', {
      leftHanded: Boolean(prefs.leftHanded),
      tap: Boolean(prefs.touchpadTap),
      mouse: device('mouse'),
      touchpad: device('touchpad'),
    }).catch(({ message }) => notify('settings', 'The mouse was not changed', message)),
  400,
);

export async function openPointerPane() {
  connected = await call('pointer.list').catch(() => connected);
  renderWindow('settings');
}

export function initPointerPane() {
  onPrefChange((key) => {
    if (key === 'leftHanded' || /^(mouse|touchpad)[A-Z]/.test(key)) send();
  });
  send();
}
