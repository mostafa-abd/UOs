/**
 * Room for apps. A system that runs from memory has little of it, and an app of Flathub brings big
 * parts with it. So the Store looks before it downloads, and says how there can be more room.
 */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { findApp } from '../data/catalog.js';
import { formatBytes } from '../data/home-files.js';
import { smallVersion } from '../data/live-apps.js';
import { freeRoom, planApp } from '../data/real-apps.js';
import { flathubId } from '../data/store-ids.js';
import { closeLayer } from '../shell/overlays.js';
import { openWindow } from '../shell/windows.js';
import { dialog } from './installer.js';

/** The words of the dialog, and where its button leads. */
export function describeRoom(name, needs, { room, live }) {
  const text = `${name} needs ${formatBytes(needs)} with its parts, and there ${room < 1000 ? 'is nothing' : `are ${formatBytes(room)}`} free`;
  return live
    ? {
        text: `${text}, because Universal OS currently runs from memory. Install it on the disk of this computer to have space for apps.`,
        window: 'setup',
        button: 'Install Universal OS…',
      }
    : {
        text: `${text}. Remove items that you do not need, then try again.`,
        window: 'cleaner',
        button: 'Open Cleaner',
      };
}

/** True when there is room. Otherwise a dialog says what is missing and what helps. */
export async function hasRoom(id, needs, known) {
  const free = known ?? (await freeRoom().catch(() => null));
  if (!free || needs <= free.room) return true;
  const { name } = findApp(id);
  const { text, window, button } = describeRoom(name, needs, free);
  const small = await smallVersion(id).catch(() => null);
  const instead = small
    ? `<button class="version" ${on('install', small.id)}><b>Get the web version</b><small>The official website in a window of its own. It needs very little space</small></button>`
    : '';
  dialog(
    id,
    `There is not enough space for ${esc(name)}`,
    `${esc(text)}`,
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('room:open', window)}>${button}</button>`,
    instead,
  );
  return false;
}

/** Asks Flathub what an app needs. When it does not answer, the install itself says why. */
export async function linuxAppFits(id) {
  const plan = await planApp(flathubId(id)).catch(() => null);
  return !plan || hasRoom(id, plan.disk, plan);
}

export const initStoreRoom = () =>
  registerActions({
    'room:open': (window) => {
      closeLayer();
      openWindow(window);
    },
  });
