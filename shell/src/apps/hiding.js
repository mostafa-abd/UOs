/** Hiding a folder or an app, and the list in System Settings that shows them again. */
import { registerActions } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { folderIcon } from '../art/icons.js';
import { appName, iconFor } from '../data/apps.js';
import { placeAt, refreshFolders } from '../data/folders.js';
import {
  canHideApp,
  findHidden,
  hiddenFolders,
  hideApp,
  isAppHidden,
  showApp,
} from '../data/hidden.js';
import { canLock } from '../data/vaults.js';
import { item } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { button, group, heading, row } from './settings-rows.js';

const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
const HOW =
  'You can show it again in System Settings, under Privacy & Security. Only a password protects it.';

/* ---------- Menus ---------- */

export const hideFolderItem = ({ path }) =>
  canLock(path) ? item('Hide', 'hide:folder', path) : '';
export const hideAppItem = (id) =>
  !canHideApp(id)
    ? ''
    : isAppHidden(id)
      ? item('Show in Apps', 'hide:show-app', id)
      : item('Hide from Apps', 'hide:app', id);

/* ---------- Settings ---------- */

const titled = (picture, name) =>
  `<span class="lock-name">${picture}<b dir="auto">${esc(name)}</b></span>`;

function folderRow({ path, name }) {
  const place = path.includes('/') ? path.split('/').slice(0, -1).join(' › ') : 'Home';
  const both = `<span class="setting-buttons">${button('hide:open', esc(path), 'Open')}${button('hide:show-folder', esc(path), 'Show Again')}</span>`;
  return row(titled(folderIcon(), name), both, esc(place));
}

/** Empty while nothing is hidden, so nobody has to read about it. */
export function hiddenPart() {
  findHidden().then((isNew) => isNew && draw());
  const rows = [
    ...hiddenFolders().map(folderRow),
    ...prefs.hiddenApps.map((id) =>
      row(titled(iconFor(id), appName(id)), button('hide:show-app', id, 'Show Again'), 'App'),
    ),
  ];
  return rows.length ? heading('Hidden') + group(...rows) : '';
}

const draw = () => $('[data-window="settings"]') && renderWindow('settings');

/* ---------- What the menus do ---------- */

async function markFolder(path, hide) {
  if (!system) return notify('files', nameOf(path), 'This only works on Universal OS itself.');
  try {
    await call('vault.hide', path, hide);
    if (hide) notify('files', `“${nameOf(path)}” is hidden`, HOW);
  } catch ({ message }) {
    notify('files', nameOf(path), message);
  }
  const around = placeAt(path.slice(0, Math.max(path.lastIndexOf('/'), 0)));
  await Promise.all([around && refreshFolders(around), findHidden(true)]);
  draw();
}

export const initHiding = (openFolder) =>
  registerActions({
    'hide:folder': (path) => markFolder(path, true),
    'hide:show-folder': (path) => markFolder(path, false),
    'hide:open': openFolder,
    'hide:app': (id) => {
      hideApp(id);
      notify('settings', `${appName(id)} is hidden`, HOW);
    },
    'hide:show-app': (id) => {
      showApp(id);
      draw();
    },
  });
