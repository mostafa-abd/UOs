/** Usage Mode: what somebody mostly does with the computer. It suggests apps and sets a few things. */
import { on } from '../core/dom.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import { symbol } from '../art/icons.js';

import { findApp, modes, rate } from '../data/catalog.js';
import { notify } from '../shell/notifications.js';
import { button, group, heading, intro, row } from './settings-rows.js';
import { computer, loadComputer } from './warden.js';

/** What really changes, in the order of the list. */
const changes = {
  developer: () => [
    row(
      'Terminal',
      '<span class="value short">In the Dock</span>',
      'Keeps it on while the lid is closed',
    ),
  ],
  gamer: () => [
    row(
      'Speed',
      `<span class="value short">${computer()?.energy.can === false ? 'Not needed' : 'Fastest'}</span>`,
      computer()?.energy.can === false
        ? 'This computer decides by itself how fast it is'
        : 'The computer can become warmer and louder. Another mode returns it to balanced',
    ),
    row(
      'Graphics',
      button('settings:open', 'drivers', 'Drivers…'),
      'A newer driver can make games faster',
    ),
  ],
};

export function modePane() {
  const choices = Object.entries(modes).map(([id, { name, about, memory }]) => {
    const small = prefs.memory < memory ? ` <bdi>Best with ${memory} GB.</bdi>` : '';
    const isNow = prefs.mode === id;
    return `<button class="setting mode" ${on('mode:set', id)} aria-pressed="${isNow}"><span>${name}<small>${about}${small}</small></span>${isNow ? symbol('check', 2.6) : ''}</button>`;
  });
  const what = changes[prefs.mode]?.() ?? [];
  const apps = modes[prefs.mode].apps.map((id) =>
    row(findApp(id).name, button('store:find', id, 'View in Store'), rate(findApp(id)).label),
  );
  return (
    intro(
      'mode',
      'What you mainly use this computer for. It suggests apps and adjusts some settings.',
    ) +
    group(...choices) +
    (what.length ? heading('Settings it applies') + group(...what) : '') +
    (apps.length ? heading('Suggested apps') + group(...apps) : '')
  );
}

export const openModePane = () => loadComputer();

/** Fast for games, and balanced again after that. */
async function setSpeed(before) {
  if (!installed || (prefs.mode !== 'gamer' && before !== 'gamer')) return;
  const all = await loadComputer();
  if (!all?.energy.can) return;
  const mode = prefs.mode === 'gamer' ? 'fast' : 'balanced';
  await call('computer.ask', 'energy', { mode }).catch(({ message }) =>
    notify('settings', 'The speed was not changed', message),
  );
  loadComputer();
}

export function initModePane() {
  if (!system) return;
  let before = prefs.mode;
  onPrefChange((key) => {
    if (key !== 'mode' || before === prefs.mode) return;
    setSpeed(before);
    before = prefs.mode;
  });
}
