import { symbol } from '../art/icons.js';
import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { iconFor } from '../data/apps.js';
import { findApp, rate, sources, versionName, wayOf, ways } from '../data/catalog.js';
import { canSearch, keepLiveApp, otherVersions } from '../data/live-apps.js';
import { showActivity } from '../shell/menu-bar.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { closeWindow, renderWindow } from '../shell/windows.js';

/** Installs are simulated: nothing is downloaded and nothing is run. */
export const progress = new Map();

export const needsSetup = (app) => ways[wayOf(app)].setup && !prefs.connected.includes(wayOf(app));

function install(id) {
  closeLayer();
  const app = findApp(id);
  if (needsSetup(app)) return askSetup(wayOf(app), id);
  keepLiveApp(id);
  if (progress.has(id) || prefs.installed.includes(id) || rate(app).level === 'no') return;
  progress.set(id, 0);
  renderWindow('store');
  const timer = setInterval(() => {
    const value = progress.get(id) + 4;
    progress.set(id, value);
    showActivity(id, value);
    const ring = document.querySelector(`[data-progress="${id}"]`);
    if (ring) ring.style.setProperty('--done', `${value}%`);
    if (value < 100) return;
    clearInterval(timer);
    progress.delete(id);
    if (!progress.size) showActivity(null);
    setPref('installed', [...prefs.installed, id]);
    notify(id, app.name, 'Installed. Find it in the dock and in Apps.');
  }, 70);
}

function remove(id) {
  closeLayer();
  closeWindow(id);
  setPref(
    'installed',
    prefs.installed.filter((other) => other !== id),
  );
  const kept = Object.entries(prefs.liveApps).filter(([other]) => other !== id);
  setPref('liveApps', Object.fromEntries(kept));
}

const dialog = (id, title, text, buttons) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}">${iconFor(id)}<h2>${title}</h2><p>${text}</p><div>${buttons}</div></div>`,
    { dim: true },
  );

/** Finds the versions of an app and offers first what runs on this computer alone. */
async function chooseVersion(id) {
  const app = findApp(id);
  const fromApple = app.source === 'apple';
  if (!canSearch() || wayOf(app) === 'direct') return install(id);
  dialog(
    id,
    app.name,
    'Looking for a version that runs on this computer…',
    `<button ${on('layer:close')}>Cancel</button>`,
  );
  const looking = document.querySelector('.dialog');
  const others = await otherVersions(id).catch(() => []);
  // The dialog was closed, or another one took its place.
  if (!looking?.isConnected) return;
  if (!others.length && !fromApple) return install(id);

  const best = others.find((version) => rate(version).level !== 'no');
  const choice = (version) => {
    const { level, reason } = rate(version);
    const way = wayOf(version);
    // An app on another device needs a full sentence, or people expect it to be installed here.
    const note = ['iphone', 'mac'].includes(way) ? ways[way].about : reason;
    const notes = [note, version === best && !version.similar ? 'best for this computer' : ''];
    const name = version.similar ? `${version.name}, a similar app` : versionName(way);
    return `<button class="version" ${level === 'no' ? 'disabled' : on('install', version.id)}><b>${name}</b><small>${notes.filter(Boolean).join(' · ')}</small></button>`;
  };
  const play = rate(findApp('play'));
  const inPlay =
    wayOf(app) === 'iphone' && !others.some((version) => version.source === 'android')
      ? `<button class="version" ${play.level === 'no' ? 'disabled' : on('store:open', 'android')}><b>Look in Google Play</b><small>${play.level === 'no' ? play.reason : 'most iPhone apps are there too'}</small></button>`
      : '';
  const text = best
    ? 'Versions of this app:'
    : 'No version was found that runs on this computer alone.';
  closeLayer();
  openLayer(
    `<div class="dialog versions glass thick" role="dialog" aria-label="${app.name}">${iconFor(id)}<h2>${app.name}</h2><p>${text}</p>${others.map(choice).join('')}${inPlay}${choice(app)}<div><button ${on('layer:close')}>Cancel</button></div></div>`,
    { dim: true },
  );
}

/** Connecting is simulated too: the prototype talks to no other device. */
function askSetup(way, app = '') {
  const { icon, title, text, button } = ways[way].setup;
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}"><span class="way-icon">${symbol(icon)}</span><h2>${title}</h2><p>${text}</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('setup', `${way} ${app}`)}>${button}</button></div></div>`,
    { dim: true },
  );
}

/** Connects a way, and then installs the app that asked for it, if there was one. */
function setUp(value) {
  const [way, app] = value.split(' ');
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
  const place = prefs.isolateWindowsApps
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

const confirmRemove = (id) =>
  dialog(
    id,
    `Remove ${findApp(id).name}?`,
    'The app and its private space will be deleted.',
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('uninstall', id)}>Remove</button>`,
  );

export const initInstaller = () =>
  registerActions({
    install,
    'install:choose': chooseVersion,
    setup: setUp,
    'setup:ask': (way) => askSetup(way),
    'setup:remove': disconnect,
    uninstall: remove,
    'uninstall:ask': confirmRemove,
    'installer:open': openInstaller,
  });
