/** Power & Lock: when the display turns off, when the screen locks, the power button, the lid. */
import { runAction } from '../core/actions.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import { attempt } from '../shell/device.js';
import { onKeyFromSystem } from '../shell/real-windows.js';
import { renderWindow } from '../shell/windows.js';
import { lockNoteRow } from './look-pane.js';
import { group, intro, row, select } from './settings-rows.js';

/** The prototype shows everything. */
let connected = { lid: !system, battery: !system };

const minutes = [2, 5, 10, 20, 30].map((count) => [count, `${count} minutes`]);

function lockRow() {
  const name = 'Ask for the password';
  const text = (state, detail) => row(name, `<span class="value">${state}</span>`, detail);
  if (system && !installed) return text('No password', 'It comes with the installation on a disk');
  if (!Number(prefs.screenOff))
    return text('Never', 'The screen locks by itself only after the display turned off');
  return select(
    'lockAfter',
    name,
    [['0', 'At once'], ...minutes, ['never', 'Never']],
    'After the display turned off',
  );
}

export const powerPane = () =>
  intro('power', 'What happens when nobody is here, and what the buttons do.') +
  group(
    select('screenOff', 'Turn the display off after', [...minutes, ['0', 'Never']]),
    lockRow(),
    lockNoteRow(),
  ) +
  `<p class="setting-note">${connected.battery ? 'On battery the display turns off in half the time. ' : ''}Videos keep it on.</p>` +
  group(
    select('powerButton', 'Power button', [
      ['off', 'Shuts down'],
      ['ask', 'Asks before it shuts down'],
      ['sleep', 'Sleep'],
    ]),
    ...(connected.lid
      ? [
          select('lidClose', 'When the lid closes', [
            ['sleep', 'Sleep'],
            ['stay', 'Stay on'],
          ]),
        ]
      : []),
  );

const idle = () => [
  prefs.keepAwake ? 0 : Number(prefs.screenOff),
  prefs.lockAfter === 'never' ? null : Number(prefs.lockAfter),
  prefs.keepAwake ? 0 : Number(prefs.saverAfter),
];
const buttons = () => [prefs.powerButton, prefs.lidClose];

export async function openPowerPane() {
  connected = await call('buttons.list').catch(() => connected);
  renderWindow('settings');
}

export function initPowerPane() {
  onPrefChange((key) => {
    if (key === 'screenOff' || key === 'lockAfter' || key === 'keepAwake' || key === 'saverAfter')
      attempt('The time was not changed', 'idle.set', ...idle());
    if (key === 'powerButton' || key === 'lidClose')
      attempt('The button was not changed', 'buttons.set', ...buttons());
  });
  onKeyFromSystem('power', () => runAction('power:ask-off'));
  call('idle.set', ...idle()).catch(() => {});
  call('buttons.set', ...buttons()).catch(() => {});
}
