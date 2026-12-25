/**
 * How the apps of the shell open a file or a link: from Files, and when another program hands one
 * over, such as a browser with a download.
 */
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, onSystem } from '../core/system.js';
import { appName, plainName } from '../data/apps.js';
import { eventsFrom } from '../data/event-files.js';
import { systemApps } from '../data/system-apps.js';
import { isWindowsProgram, shellId } from '../data/store-ids.js';
import { throughDoor } from '../shell/app-lock.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { openWindow } from '../shell/windows.js';
import { composeTo } from './mail.js';

const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);

/** Events that wait for the answer whether they come into the calendar. */
let waiting = [];

async function askForEvents(path) {
  waiting = eventsFrom(await call('files.text', path));
  if (!waiting.length) throw new Error('There are no events in this file that Calendar can keep.');
  const list = waiting.slice(0, 5).map(({ title, date }) => `<li>${esc(title)} · ${date}</li>`);
  const more = waiting.length > 5 ? `<li>and ${waiting.length - 5} more</li>` : '';
  const what = waiting.length > 1 ? `${waiting.length} events` : 'this event';
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Add to Calendar"><h2>Add ${what} to Calendar?</h2><ul class="found-events">${list.join('')}${more}</ul><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('calendar:import')}>Add</button></div></div>`,
    { dim: true },
  );
}

/** Adds the events of the file that was opened last. */
function importEvents() {
  closeLayer();
  const first = Math.max(0, ...prefs.events.map(({ id }) => id));
  const events = waiting.splice(0).map((event, i) => ({ ...event, id: first + i + 1 }));
  setPref('events', [...prefs.events, ...events]);
  openWindow('calendar');
}

/** Files that an app opens in another way than with "<app>:open". */
const files = {
  files: (path) => runAction('files:open-path', path),
  calendar: askForEvents,
};

/** A Windows program works on a copy, and what it saves comes back into the file. */
async function openInWindows(id, path) {
  const { running, name } = await throughDoor(() => call('wine.open', id, path));
  if (!running) return;
  const place = `“${name}” is in the folder Documents of this program. Open it there.`;
  notify(id, `${plainName(id)} is running already`, place);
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
  /** "geo:30.05,31.23?z=12", or with a question: "geo:0,0?q=Cairo". */
  maps(link) {
    const [, place, query = ''] = /^geo:([^?;]*)[^?]*\??(.*)$/i.exec(link) ?? [];
    const [north, east] = (place ?? '').split(',').map(Number);
    const more = new URLSearchParams(query);
    const page = new URL('https://www.openstreetmap.org/');
    if (more.get('q')) {
      page.pathname = '/search';
      page.searchParams.set('query', more.get('q'));
    } else if (Number.isFinite(north) && Number.isFinite(east)) {
      page.searchParams.set('mlat', north);
      page.searchParams.set('mlon', east);
      const zoom = Math.min(19, Math.max(1, Number(more.get('z')) || 15));
      page.hash = `map=${zoom}/${north}/${east}`;
    } else throw new Error('This link names no place.');
    return call('web.open', page.href);
  },
};

async function openLink(app, link) {
  try {
    await (links[app] ?? ((address) => runAction(`${app}:link`, address)))(link);
  } catch ({ message }) {
    notify(app, 'The link was not opened', message);
  }
}

/** What other programs hand over. The bridge has checked the paths, the links and the name. */
function onHandedOver({ start, at, app, items = [], problem }) {
  if (problem) return notify('files', 'This was not opened', problem);
  const id = shellId(start ?? app ?? '');
  if (start === 'office' && at) return runAction('office:home', at);
  if (start) {
    if (systemApps[id] || prefs.installed.includes(id)) return runAction('dock:open', id);
    return notify(
      'files',
      'This app is not installed',
      'The shortcut leads to an app that is gone.',
    );
  }
  if (!items.length) return systemApps[id] && openWindow(id);
  for (const { path, link, folder } of items) {
    if (link) openLink(id, link);
    else if (folder) runAction('files:open-path', path);
    else if (id) openInShell(id, path);
    else notify('files', nameOf(path), `${appName('files')} knows no app for this file yet.`);
  }
}

/** What became of a file that a Windows program has changed. */
function onGiven({ program, beside, failed, reason }) {
  if (beside)
    notify(
      'files',
      'Both versions were kept',
      `The file was also changed somewhere else, so ${program} saved “${beside}”.`,
    );
  else
    notify(
      'files',
      `“${failed}” was not saved`,
      `${reason}. The new version is still in ${program}.`,
    );
}

export function initOpeners() {
  registerActions({ 'calendar:import': importEvents });
  onSystem('open', onHandedOver);
  onSystem('wine', ({ given }) => given && onGiven(given));
}
