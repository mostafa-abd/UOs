import { symbol } from '../art/icons.js';
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { iconFor } from '../data/apps.js';
import {
  canStart,
  findApp,
  needsInstaller,
  rate,
  sources,
  versionName,
  wayOf,
  ways,
} from '../data/catalog.js';
import { canSearch, keepLiveApp, otherVersions } from '../data/live-apps.js';
import { androidId, isWebApp, isWindowsProgram } from '../data/store-ids.js';
import { installApp, openApp, removeApp } from '../data/real-apps.js';
import { showActivity } from '../shell/menu-bar.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { closeWindow, renderWindow } from '../shell/windows.js';

/** How far each installation is, in percent. */
export const progress = new Map();
/** Apps that are being removed at the moment. */
export const leaving = new Set();

export const needsSetup = (app) => ways[wayOf(app)].setup && !prefs.connected.includes(wayOf(app));

export function showProgress(id, value) {
  progress.set(id, value);
  showActivity(id, value);
  const ring = document.querySelector(`[data-progress="${CSS.escape(id)}"]`);
  if (ring) ring.style.setProperty('--done', `${value}%`);
}

/** Takes an app out of the list, and the menu bar goes on with another one, if there is one. */
export function endProgress(id) {
  progress.delete(id);
  const [next] = progress;
  if (next) showActivity(...next);
  else showActivity(null);
}

/** Says why something did not work. The reason can come from outside, so it is only text. */
export const fail = (id, title, reason) =>
  dialog(
    id,
    title,
    `${esc(reason)}.`.replace(/([.!?])\.$/, '$1'),
    `<button class="primary" ${on('layer:close')}>OK</button>`,
  );

/** On Universal OS the app is really downloaded and installed. */
async function installReally(id) {
  const app = findApp(id);
  if (progress.has(id) || prefs.installed.includes(id)) return;
  if (needsInstaller(app)) return runAction('windows:maker', id);
  if (!canStart(app)) return chooseVersion(id);
  if (androidId(id)) return runAction('android:get', id);
  showProgress(id, 0);
  renderWindow('store');
  try {
    await installApp(id, (value) => showProgress(id, value));
    notify(id, findApp(id).name, 'Installed. Find it in the dock and in Apps.');
  } catch ({ message }) {
    fail(id, `${app.name} was not installed`, message);
  } finally {
    endProgress(id);
    renderWindow('store');
  }
}

/** Opens an installed app in its own window, and says so when that does not work. */
export async function startApp(id) {
  try {
    await openApp(id);
  } catch ({ message, running }) {
    if (running) return runAction('app:running', id);
    fail(id, `${findApp(id)?.name ?? 'This app'} did not open`, message);
  }
}

/** Elsewhere installs are simulated: nothing is downloaded and nothing is run. */
function install(id) {
  closeLayer();
  if (system) return installReally(id);
  const app = findApp(id);
  if (needsSetup(app)) return askSetup(wayOf(app), id);
  keepLiveApp(id);
  if (progress.has(id) || prefs.installed.includes(id) || rate(app).level === 'no') return;
  progress.set(id, 0);
  renderWindow('store');
  const timer = setInterval(() => {
    const value = progress.get(id) + 4;
    showProgress(id, value);
    if (value < 100) return;
    clearInterval(timer);
    endProgress(id);
    setPref('installed', [...prefs.installed, id]);
    notify(id, app.name, 'Installed. Find it in the dock and in Apps.');
  }, 70);
}

async function removeReally(id) {
  if (leaving.has(id)) return;
  const app = findApp(id);
  leaving.add(id);
  renderWindow('store');
  try {
    await removeApp(id);
  } catch ({ message }) {
    fail(id, `${app.name} was not removed`, message);
  } finally {
    leaving.delete(id);
    renderWindow('store');
  }
}

function remove(id) {
  closeLayer();
  if (system) return removeReally(id);
  closeWindow(id);
  setPref(
    'installed',
    prefs.installed.filter((other) => other !== id),
  );
  const kept = Object.entries(prefs.liveApps).filter(([other]) => other !== id);
  setPref('liveApps', Object.fromEntries(kept));
}

export const dialog = (id, title, text, buttons) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}">${iconFor(id)}<h2>${title}</h2><p>${text}</p><div>${buttons}</div></div>`,
    { dim: true },
  );

/** Finds the versions of an app and offers first what runs on this computer alone. */
async function chooseVersion(id) {
  const app = findApp(id);
  const fromApple = app.source === 'apple';
  if (!canSearch() || wayOf(app) === 'direct' || (system && canStart(app))) return install(id);
  dialog(
    id,
    app.name,
    'Looking for a version that runs on this computer…',
    `<button ${on('layer:close')}>Cancel</button>`,
  );
  const looking = document.querySelector('.dialog');
  let problem = '';
  const others = await otherVersions(id).catch(({ message }) => ((problem = message), []));
  // The dialog was closed, or another one took its place.
  if (!looking?.isConnected) return;
  if (!others.length && !fromApple && !system) return install(id);
  const similar = system && app.alternative ? findApp(app.alternative) : null;
  if (similar && !others.some(canStart)) others.push({ ...similar, similar: true });

  const best = others.find((version) => rate(version).level !== 'no');
  const choice = (version) => {
    const { level, reason } = rate(version);
    const way = wayOf(version);
    // An app on another device needs a full sentence, or people expect it to be installed here.
    const note = !system && ['iphone', 'mac'].includes(way) ? ways[way].about : reason;
    const notes = [note, version === best && !version.similar ? 'best for this computer' : ''];
    const name = version.similar ? `${version.name}, a similar app` : versionName(way);
    return `<button class="version" ${level === 'no' ? 'disabled' : on('install', version.id)}><b>${name}</b><small>${notes.filter(Boolean).join(' · ')}</small></button>`;
  };
  const play = rate(findApp('play'));
  const inPlay =
    wayOf(app) === 'iphone' && !others.some((version) => version.source === 'android')
      ? `<button class="version" ${play.level === 'no' ? 'disabled' : on('store:open', 'android')}><b>Look in Google Play</b><small>${play.level === 'no' ? play.reason : 'most iPhone apps are there too'}</small></button>`
      : '';
  const found = best
    ? 'Versions of this app:'
    : problem
      ? `${esc(problem)}, so other versions could not be looked up.`
      : 'No version was found that runs on this computer alone.';
  const today = best && canStart(best) ? 'This runs here today:' : null;
  const reason = needsInstaller(app)
    ? 'The Microsoft Store does not install apps here.'
    : wayOf(app) === 'windowsSpace'
      ? 'This app needs a real copy of Windows, which cannot be set up here yet.'
      : `${sources[app.source]} apps cannot start in this version of Universal OS yet.`;
  const other = needsInstaller(app) ? 'The installer of the maker may run through Wine:' : found;
  const text = system ? `${reason} ${today ?? other}` : found;
  closeLayer();
  openLayer(
    `<div class="dialog versions glass thick" role="dialog" aria-label="${app.name}">${iconFor(id)}<h2>${app.name}</h2><p>${text}</p>${others.map(choice).join('')}${inPlay}${choice(app)}<div><button ${on('layer:close')}>Cancel</button></div></div>`,
    { dim: true },
  );
}

/** Connecting is simulated too: the prototype talks to no other device. */
function askSetup(way, app = '') {
  const { icon, name, title, text, button } = ways[way].setup;
  if (system) {
    return openLayer(
      `<div class="dialog glass thick" role="alertdialog" aria-label="${name}"><span class="way-icon">${symbol(icon)}</span><h2>${name}</h2><p>This does not work in this version of Universal OS yet. ${way === 'windowsSpace' ? 'Many Windows programs run without it: open their installer in Files.' : 'No other device can be connected today.'}</p><div><button class="primary" ${on('layer:close')}>OK</button></div></div>`,
      { dim: true },
    );
  }
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}"><span class="way-icon">${symbol(icon)}</span><h2>${title}</h2><p>${text}</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('setup', `${way} ${app}`)}>${button}</button></div></div>`,
    { dim: true },
  );
}

/** Connects a way, and then installs the app that asked for it, if there was one. */
function setUp(value) {
  const [way, app] = value.split(' ');
  if (system) return askSetup(way);
  closeLayer();
  setPref('connected', [...new Set([...prefs.connected, way])]);
  notify('store', ways[way].setup.name, 'Ready to use.');
  refresh();
  if (app) install(app);
}

function disconnect(way) {
  setPref(
    'connected',
    prefs.connected.filter((other) => other !== way),
  );
  refresh();
}

/** Windows of installed apps say whether their device is there. */
const refresh = () => ['store', ...prefs.installed].forEach((id) => renderWindow(id));

function openInstaller(id) {
  const app = findApp(id);
  const { level, reason } = rate(app);
  if (prefs.installed.includes(id)) {
    return dialog(
      id,
      `${app.name} is already installed`,
      'You can open it from the dock.',
      `<button class="primary" ${on('layer:close')}>OK</button>`,
    );
  }
  if (level === 'no') {
    return dialog(
      id,
      `${app.name} cannot run here`,
      `This app ${reason}.`,
      `<button class="primary" ${on('layer:close')}>OK</button>`,
    );
  }
  const place = system
    ? 'It runs in its own sandbox and gets only the rights its makers asked for.'
    : prefs.isolateWindowsApps
      ? 'It will run in its own private space and cannot read your files until you allow it.'
      : 'Isolation is off, so it will be able to read your files.';
  dialog(
    id,
    `Install ${app.name}?`,
    `This is ${article(app)} ${sources[app.source]} app. ${ways[wayOf(app)].about} ${runsElsewhere(app) ? '' : place}`,
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('install', id)}>Install</button>`,
  );
}

const article = (app) => (app.source === 'apple' || app.source === 'android' ? 'an' : 'a');

/** Apps of a connected device never touch the files of this computer. */
const runsElsewhere = (app) => ['phone', 'iphone', 'mac'].includes(wayOf(app));

function whatLeaves(id) {
  if (system && isWebApp(id)) return 'What you saved on its website stays there.';
  if (!isWindowsProgram(id))
    return `The app and ${system ? 'all its data' : 'its private space'} will be deleted.`;
  const { with: others = [] } = findApp(id);
  const more = others.length
    ? ` ${esc(others.join(', '))} came with it and will be removed too.`
    : '';
  return `Its whole space will be deleted, with every document that was saved in it.${more}`;
}

const confirmRemove = (id) =>
  dialog(
    id,
    `Remove ${findApp(id).name}?`,
    whatLeaves(id),
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('uninstall', id)}>Remove</button>`,
  );

export const initInstaller = () =>
  registerActions({
    install,
    'app:open': startApp,
    'install:choose': chooseVersion,
    setup: setUp,
    'setup:ask': (way) => askSetup(way),
    'setup:remove': disconnect,
    uninstall: remove,
    'uninstall:ask': confirmRemove,
    'installer:open': openInstaller,
  });
