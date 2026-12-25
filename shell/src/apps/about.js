import { esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { thumbnail } from '../art/wallpapers.js';
import { deviceNames } from '../data/catalog.js';
import { nameOfSystem } from '../data/updates.js';
import { knownFacts } from '../shell/device.js';
import { factRows, LIVE_NOTE } from './device-panes.js';

const samples = () => [
  ['Computer', deviceNames[prefs.memory]],
  ['Memory', `${prefs.memory} GB (demo)`],
  ['Base', 'Debian 13 (planned)'],
];

/** The short list. General in System Settings has the rest. */
function facts() {
  const about = knownFacts();
  if (!about) return [['Computer', 'Not known yet']];
  return factRows(about).filter(([name]) => !['Graphics', 'Kernel'].includes(name));
}

export const about = {
  render: () => ({
    className: 'about',
    heading: '',
    body: `<div class="laptop"><i style="background-image:url(${thumbnail(prefs.wallpaper)})"></i></div>
      <h2>Universal OS</h2><p>${system ? esc(nameOfSystem(knownFacts()?.version)) : 'Prototype 0.1'}</p>
      <dl>${(system ? facts() : samples()).map(([name, text]) => `<dt>${name}</dt><dd>${text}</dd>`).join('')}</dl>
      ${knownFacts()?.live ? `<p>${LIVE_NOTE}</p>` : ''}
      <button class="text-button" ${on('settings:open', 'general')}>More Info…</button>
      <button class="text-button" ${on('report:open')}>Report a Problem…</button>
      <small>© 2026 Mostafa Abd. All rights reserved.</small>`,
  }),
};
