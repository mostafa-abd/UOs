/**
 * How the apps of the shell open a file or a link: from Files, and when another program hands one
 * over, such as a browser with a download.
 */
import { runAction } from '../core/actions.js';
import { prefs } from '../core/prefs.js';
import { call, onSystem } from '../core/system.js';
import { appName, plainName } from '../data/apps.js';
import { automationOf } from '../data/automation-apps.js';
import { systemApps } from '../data/system-apps.js';
import { isWindowsProgram, shellId } from '../data/store-ids.js';
import { throughDoor } from '../shell/app-lock.js';
import { notify } from '../shell/notifications.js';
import { openWindow } from '../shell/windows.js';
import { askForFile } from './calendar-files.js';
import { importFile } from './contacts.js';
import { composeTo } from './mail.js';

const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);

/** Files that an app opens in another way than with "<app>:open". */
const files = {
  files: (path) => runAction('files:open-path', path),
  calendar: askForFile,
  contacts: importFile,
};

/** A Windows program works on a copy, and what it saves comes back into the file. */
async function openInWindows(id, path) {
  const { running, name } = await throughDoor(() => call('wine.open', id, path));
  if (!running) return;
  const place = `“${name}” is in the folder Documents of this program. Open it there.`;
  notify(id, `${plainName(id)} is already running`, place);
}

/** Opens a file with an app of the shell, or with a Windows program. */
export async function openInShell(app, path) {
  try {
    if (isWindowsProgram(app)) await openInWindows(app, path);
    else await (files[app] ?? ((file) => runAction(`${app}:open`, file)))(path);
  } catch ({ message }) {
    notify(app, nameOf(path), message);
  }
}

const links = {
  mail: composeTo,
  phone: (link) => runAction('phone:number', link),
  android: (link) => call('android.link', link),
  maps: (link) => runAction('maps:go', link),
};

async function openLink(app, link) {
  try {
    await (links[app] ?? ((address) => runAction(`${app}:link`, address)))(link);
  } catch ({ message }) {
    notify(app, 'The link was not opened', message);
  }
}

/** What other programs hand over. The bridge has checked the paths, the links and the name. */
function onHandedOver({ start, at, app, items = [], most, problem }) {
  if (problem) return notify('files', 'This could not be opened', problem);
  const id = shellId(start ?? app ?? '');
  if (start === 'office' && at) return runAction('office:home', at);
  if (start) {
    if (systemApps[id] || prefs.installed.includes(id) || automationOf(id))
      return runAction('dock:open', id);
    return notify(
      'files',
      'This app is not installed',
      'The shortcut leads to an app that no longer exists.',
    );
  }
  if (!items.length) return systemApps[id] && openWindow(id);
  if (most)
    notify(
      'files',
      'Not everything was opened',
      `Only ${most} items can be opened at the same time. Open the others afterwards.`,
    );
  for (const { path, link, folder } of items) {
    if (link) openLink(id, link);
    else if (folder) runAction('files:open-path', path);
    else if (id) openInShell(id, path);
    else
      notify('files', nameOf(path), `${appName('files')} does not have an app for this file yet.`);
  }
}

/** What became of a file that a Windows program has changed. */
function onGiven({ program, beside, failed, reason }) {
  if (beside)
    notify(
      'files',
      'Both versions were kept',
      `The file was also changed in another place, so ${program} saved “${beside}”.`,
    );
  else
    notify(
      'files',
      `“${failed}” was not saved`,
      `${reason}. The new version is still in ${program}.`,
    );
}

export function initOpeners() {
  onSystem('open', onHandedOver);
  onSystem('wine', ({ given }) => given && onGiven(given));
}
