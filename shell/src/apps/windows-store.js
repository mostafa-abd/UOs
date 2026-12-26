/**
 * Programs of the Microsoft Store and of winget. The bridge loads the installer of the maker,
 * compares its checksum with the list, and installs it without questions in a space of its own.
 */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { appName } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { formatBytes } from '../data/home-files.js';
import { installApp, showWindowsProgram, windowsSupport } from '../data/real-apps.js';
import { windowsId } from '../data/store-ids.js';
import { notify } from '../shell/notifications.js';
import { closeLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import { dialog, endProgress, fail, progress, showProgress } from './installer.js';
import { hasRoom } from './store-room.js';
import { bringWine, WINE } from './windows-programs.js';

/** Every program gets a drive C of its own. */
const SPACE = 4e8;

/** "Get" in the Store. The first program brings Wine, so that is explained once. */
async function get(id) {
  const { name } = findApp(id);
  if (progress.has(id)) return;
  if (progress.has(WINE))
    return notify(WINE, name, 'Windows support is still being downloaded. Try again afterwards.');
  let support;
  try {
    support = await windowsSupport();
  } catch (error) {
    return fail(id, `${esc(name)} was not installed`, error);
  }
  if (support.installed) return install(id);
  if (!(await hasRoom(id, support.disk + SPACE))) return;
  dialog(
    id,
    `Get ${esc(name)} with Windows support?`,
    `${esc(name)} is a Windows program and runs through Wine. Wine is downloaded once: about ${formatBytes(support.download)}, and ${formatBytes(support.disk)} on the disk. Each program then takes about ${formatBytes(SPACE)} more. Wine does not run every Windows program.`,
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('windows:program-first', id)}>Get Both</button>`,
  );
}

async function withWine(id) {
  closeLayer();
  if (await bringWine()) install(id);
}

async function install(id) {
  const { name } = findApp(id);
  showProgress(id, 0);
  renderWindow('store');
  try {
    const { installer } = await showWindowsProgram(windowsId(id));
    if (!installer) throw new Error('Its developer offers no installer that can run here');
    // An installer is packed, and needs room for itself and for what is in it.
    if (!(await hasRoom(id, SPACE + (installer.size ?? 0) * 4))) return;
    const { programs = [] } = (await installApp(id, (value) => showProgress(id, value))) ?? {};
    const [first] = programs;
    notify(
      first?.id ?? id,
      first ? appName(first.id) : name,
      'Installed. You can find it in the dock and in Apps.',
    );
  } catch (error) {
    fail(id, `${esc(name)} was not installed`, error);
  } finally {
    endProgress(id);
    renderWindow('store');
  }
}

export const initWindowsStore = () =>
  registerActions({ 'windows:program': get, 'windows:program-first': withWine });
