/** Only in the preview: ways that need a device or a copy of Windows, as they are planned. */
import { symbol } from '../art/icons.js';
import { on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { ways } from '../data/catalog.js';
import { computerMemory } from '../data/computer.js';

function device([id, { setup }]) {
  const { name, icon, text, button, memory = 0 } = setup;
  const ready = prefs.connected.includes(id);
  const fits = computerMemory() >= memory;
  const status = ready
    ? 'Ready'
    : fits
      ? 'Not set up'
      : `Not for this computer · needs ${memory} GB`;
  const action = ready
    ? `<button class="get" ${on('setup:remove', id)}>${id === 'windowsSpace' ? 'Remove' : 'Disconnect'}</button>`
    : `<button class="get" ${fits ? on('setup:ask', id) : 'disabled'}>${fits ? button : 'Unavailable'}</button>`;
  return `<article class="store-row store-way"><span class="way-icon">${symbol(icon)}</span><div><b>${name}</b><span>${text}</span><small class="rating ${ready ? 'ok' : fits ? '' : 'no'}">${status}</small></div>${action}</article>`;
}

export const devicesPage = () =>
  Object.entries(ways)
    .filter(([, way]) => way.setup)
    .map(device)
    .join('');
