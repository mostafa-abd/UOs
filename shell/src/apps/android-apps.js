/**
 * Android apps on Universal OS itself. Android is downloaded when the user wants the first app,
 * with Google Play or without it, and runs only while one of its apps is open.
 */
import { symbol } from '../art/icons.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { call } from '../core/system.js';
import { findApp } from '../data/catalog.js';
import { formatBytes } from '../data/home-files.js';
import { ANDROID } from '../data/live-apps.js';
import {
  androidSupport,
  deleteAndroid,
  getAndroid,
  googleNumber,
  installApk,
  lookIntoApk,
  onAndroid,
  showInPlay,
  stopAndroid,
} from '../data/real-apps.js';
import { shellId } from '../data/store-ids.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import { dialog, endProgress, fail, progress, showProgress, startApp } from './installer.js';

const PLAY = 'play';
const FDROID = 'android-org.fdroid.fdroid';
/** The page of Google where people register an Android that Google does not know. */
const REGISTER = 'https://www.google.com/android/uncertified';

/** The last answer about Android, for the Store. */
let support = null;
/** What the user wanted when Android was missing: { path } of an .apk or { id } of an app. */
let wanted = {};
/** The name of the .apk that is being installed. Android takes one after the other. */
let installing = null;

const cancel = `<button ${on('layer:close')}>Cancel</button>`;
const close = `<button class="primary" ${on('layer:close')}>OK</button>`;
const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
/** Changes a dialog only as long as it is still the one on the screen. */
const isShown = (title) =>
  document.querySelector('#layer .dialog')?.getAttribute('aria-label') === title;

/** Fresh facts, or null after a dialog has said why there are none or why Android cannot run. */
async function check(title) {
  try {
    support = await androidSupport();
  } catch ({ message }) {
    return void fail(ANDROID, title, message);
  }
  if (support.problem) return void fail(ANDROID, title, support.problem);
  if (support.busy || progress.has(ANDROID))
    return void notify(ANDROID, 'Android is still being set up', 'Try again after that.');
  return support;
}

/* ---------- Setting up ---------- */

const sizes = ({ download, disk }) =>
  `Downloads ${formatBytes(download)} and takes ${formatBytes(disk)}.`;

/** Both kinds of Android, with what each of them asks from the user. */
function choose(next = {}) {
  wanted = next;
  const kind = (value, name, about, { problem, ...size }) =>
    `<button class="version" ${problem ? 'disabled' : on('android:set-up', value)}><b>${name}</b><small>${problem ? `${esc(problem)}.` : `${sizes(size)} ${about}`}</small></button>`;
  const what = next.path
    ? `${esc(nameOf(next.path))} needs Android, which is`
    : 'Android apps run in a real Android inside Universal OS. It is';
  const slow = support.warning ? ` ${esc(support.warning)}` : '';
  const title = 'Set up Android apps?';
  closeLayer();
  openLayer(
    `<div class="dialog versions glass thick" role="dialog" aria-label="${title}"><span class="way-icon">${symbol('android')}</span><h2>${title}</h2><p>${what} downloaded once from the servers of the Waydroid project. Not every app works in it.${slow}</p>${kind('free', 'Without Google', 'Apps come from F-Droid, a store of free apps, or from .apk files.', support.free)}${kind('play', 'With Google Play', 'Needs a Google account, and you register this computer with Google once.', support.play)}<div>${cancel}</div></div>`,
    { dim: true },
  );
}

/** Answers with false after a dialog has said why it did not work. */
async function download(google, problem) {
  closeLayer();
  if (progress.has(ANDROID)) return false;
  showProgress(ANDROID, 0);
  renderWindow('store');
  try {
    await getAndroid(google, (value) => showProgress(ANDROID, value));
    return true;
  } catch ({ message }) {
    fail(ANDROID, problem, message);
    return false;
  } finally {
    endProgress(ANDROID);
    await readAndroid();
  }
}

async function setUp(kind) {
  const { path } = wanted;
  const google = kind === 'play';
  if (!(await download(google, 'Android was not set up'))) return;
  if (path) ask(path);
  else if (google) offerRegistration();
  else offerFdroid();
}

async function askUpdate() {
  if (!(await check('Android cannot be updated'))) return;
  dialog(
    ANDROID,
    'Update Android?',
    `If there is a newer Android, it is downloaded: up to ${formatBytes(support[support.google ? 'play' : 'free'].download)}. Open Android apps are closed first. Your apps stay.`,
    `${cancel}<button class="primary" ${on('android:update')}>Update</button>`,
  );
}

async function update() {
  if (await download(support.google, 'Android was not updated'))
    notify(ANDROID, 'Android is up to date', 'Your apps are as they were.');
}

const offerFdroid = () =>
  dialog(
    ANDROID,
    'Android is ready',
    'F-Droid is a store of free and open apps, without an account. You can also open an .apk file in Files.',
    `<button ${on('layer:close')}>Not Now</button><button class="primary" ${on('android:fdroid')}>Get F-Droid</button>`,
  );

/* ---------- Google Play ---------- */

const offerRegistration = () =>
  dialog(
    ANDROID,
    'Android is ready',
    'One step is left for Google Play. Google does not know this Android yet, so you register it once with your own account. Until then Google Play says that the device is not certified.',
    `<button ${on('layer:close')}>Later</button><button class="primary" ${on('android:number')}>Register</button>`,
  );

async function showNumber() {
  const title = 'Register this Android with Google';
  closeLayer();
  dialog(
    ANDROID,
    title,
    'Android starts and asks Google for its number. This can take some minutes.',
    `<button ${on('layer:close')}>Cancel</button>`,
  );
  let number;
  try {
    number = await googleNumber();
  } catch ({ message }) {
    if (isShown(title)) fail(ANDROID, 'There is no number yet', message);
    return;
  }
  if (!isShown(title)) return;
  dialog(
    ANDROID,
    title,
    `1. Copy this number: <b style="user-select:text">${esc(number)}</b><br>2. Open the page of Google, sign in, enter the number and choose Register.<br>3. Wait a few minutes. Then choose Restart, which opens Google Play.`,
    `<button ${on('android:copy', number)}>Copy</button><button ${on('android:restart')}>Restart</button><button class="primary" ${on('android:register')}>Open Page</button>`,
  );
}

async function copyNumber(number) {
  try {
    await navigator.clipboard.writeText(number);
    notify(ANDROID, 'The number is copied', 'Paste it on the page of Google.');
  } catch {
    notify(ANDROID, 'The number was not copied', 'Type it on the page of Google.');
  }
}

/** The dialog stays open behind the browser, because its last step comes after the page. */
const openPage = () =>
  call('web.open', REGISTER, false).catch(({ message }) =>
    fail(ANDROID, 'The page did not open', message),
  );

async function restart() {
  closeLayer();
  try {
    await stopAndroid();
  } catch ({ message }) {
    return fail(ANDROID, 'Android did not stop', message);
  }
  startApp(PLAY);
}

/** "Get" in the Store. Only Google Play itself can install what it has. */
async function get(id) {
  const name = findApp(id)?.name ?? 'This app';
  if (!(await check(`${name} cannot be installed`))) return;
  if (!support.installed) return choose({ id });
  if (!support.google) {
    const { problem, ...size } = support.play;
    if (problem) return fail(ANDROID, 'Google Play cannot be added', problem);
    return dialog(
      ANDROID,
      'Add Google Play?',
      `${id === PLAY ? '' : `${name} comes from Google Play. `}Your Android was set up without it. ${sizes(size)} It replaces the Android of now, and your apps stay. You need a Google account and register this computer with Google once.`,
      `${cancel}<button class="primary" ${on('android:set-up', 'play')}>Download</button>`,
    );
  }
  if (id === PLAY) return startApp(PLAY);
  try {
    await showInPlay(id);
    notify(PLAY, name, 'Install it in Google Play, and keep that window open until it is done.');
  } catch ({ message }) {
    fail(ANDROID, `${name} was not found`, message);
  }
}

/* ---------- .apk files ---------- */

/** Asks before anything is downloaded or installed. */
async function open(path) {
  const title = `${esc(nameOf(path))} did not open`;
  if (!(await check(title))) return;
  try {
    await lookIntoApk(path);
  } catch ({ message }) {
    return fail(ANDROID, title, message);
  }
  if (support.installed) ask(path);
  else choose({ path });
}

const ask = (path) =>
  dialog(
    ANDROID,
    `Install ${esc(nameOf(path))}?`,
    'It will run in the Android space. It cannot see your files, but it can use the internet, and Android asks you before it uses more. Only install apps from makers you trust.',
    `${cancel}<button class="primary" ${on('android:install', path)}>Install</button>`,
  );

/** Without a path it installs F-Droid. */
async function install(path) {
  const name = path ? nameOf(path) : 'F-Droid';
  const title = `Installing ${name}`;
  if (installing) {
    return dialog(ANDROID, `${esc(installing)} is still being installed`, 'Wait for it.', close);
  }
  installing = name;
  closeLayer();
  dialog(
    ANDROID,
    esc(title),
    'Android starts first, which can take some minutes on a slow computer.',
    `<button class="primary" ${on('layer:close')}>Hide</button>`,
  );
  try {
    const app = await installApk(path);
    if (isShown(title)) closeLayer();
    const where = app ? 'Find it in the dock and in Apps.' : 'It has no window of its own.';
    notify(app?.id ?? ANDROID, app?.name ?? name, `Installed. ${where}`);
  } catch ({ message }) {
    fail(ANDROID, `${esc(name)} was not installed`, message);
  } finally {
    installing = null;
    renderWindow('store');
  }
}

/* ---------- Android itself, in the Store ---------- */

export async function readAndroid() {
  support = await androidSupport().catch(() => null);
  renderWindow('store');
}

const line = (icon, name, about, state, button) =>
  `<article class="store-row"><span class="way-icon">${symbol(icon)}</span><div><b>${name}</b><span>${about}</span><small class="rating">${state}</small></div>${button}</article>`;

export function androidRows() {
  if (!support) return '';
  const { installed, google, problem, free } = support;
  const busy = progress.has(ANDROID) || support.busy;
  const state = busy
    ? 'Being set up. Unpacking takes a while'
    : installed
      ? `Installed · ${google ? 'with Google Play' : 'without Google Play'}`
      : problem
        ? `Cannot run here · ${esc(problem)}`
        : `Not installed · from ${formatBytes(free.download)}`;
  const button = busy
    ? `<span class="progress-ring" data-progress="${ANDROID}" style="--done:${progress.get(ANDROID) ?? 0}%" role="progressbar" aria-label="Installing"></span>`
    : installed
      ? `<button class="get" ${on('android:update-ask')}>Update</button><button class="get" ${on('android:remove-ask')}>Remove</button>`
      : problem
        ? '<button class="get" disabled>Unavailable</button>'
        : `<button class="get" ${on('android:choose')} aria-label="Get Android apps">Get</button>`;
  const rows = [
    line('android', 'Android apps', 'A real Android for apps and .apk files', state, button),
  ];
  if (installed && !busy && !prefs.installed.includes(shellId(FDROID))) {
    const label = `<button class="get" ${on('android:fdroid')} aria-label="Get F-Droid">Get</button>`;
    const size = `About ${formatBytes(support.fdroid)}`;
    rows.push(line('bag', 'F-Droid', 'A store of free apps, without an account', size, label));
  }
  if (installed && google && !busy) {
    const label = `<button class="get" ${on('android:number')}>Register</button>`;
    const text = 'Needed once, or Google Play refuses to work';
    rows.push(line('play', 'Register with Google', text, 'With your own Google account', label));
  }
  return rows.join('');
}

const askRemove = () =>
  dialog(
    ANDROID,
    'Remove Android?',
    'Every Android app will be deleted with all its data, and it cannot be brought back.',
    `${cancel}<button class="primary" ${on('android:remove')}>Remove</button>`,
  );

async function remove() {
  closeLayer();
  try {
    await deleteAndroid();
  } catch ({ message }) {
    fail(ANDROID, 'Android was not removed', message);
  }
  readAndroid();
}

export function initAndroidApps() {
  // The first window comes late, and without a word it would look as if nothing happened.
  onAndroid(({ starting }) => {
    if (starting && !installing)
      notify(ANDROID, 'Android is starting', 'This can take some minutes on a slow computer.');
  });
  registerActions({
    'android:choose': async () => (await check('Android cannot run here')) && choose(),
    'android:set-up': setUp,
    'android:update-ask': askUpdate,
    'android:update': update,
    'android:get': get,
    'android:open': open,
    'android:install': install,
    'android:fdroid': () => install(),
    'android:number': showNumber,
    'android:copy': copyNumber,
    'android:register': openPage,
    'android:restart': restart,
    'android:remove-ask': askRemove,
    'android:remove': remove,
  });
}
