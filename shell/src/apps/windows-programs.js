/** Opening .exe and .msi files on Universal OS itself. Wine is downloaded the first time. */
import { symbol } from '../art/icons.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { call } from '../core/system.js';
import { findApp } from '../data/catalog.js';
import { formatBytes } from '../data/home-files.js';
import { realStores } from '../data/live-apps.js';
import {
  getWindowsSupport,
  lookAround,
  onInstallerStep,
  removeWindowsSupport,
  runInstaller,
  stopProgram,
  windowsSupport,
} from '../data/real-apps.js';
import { notify } from '../shell/notifications.js';
import { closeLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import { dialog, endProgress, fail, progress, showProgress, startApp } from './installer.js';

/** Windows support itself, as it is named in the list of apps. */
const WINE = 'wine';
const HONEST = 'Wine does not run every Windows program.';

/** The installer that is open at the moment: { name, id, waiting, stopped }. */
let current = null;
/** The last answer about Wine, for the Store. */
let support = null;

const cancel = `<button ${on('layer:close')}>Cancel</button>`;
const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
/** Changes a dialog only as long as it is still the one on the screen. */
const isShown = (title) =>
  document.querySelector('#layer .dialog')?.getAttribute('aria-label') === title;

/** Asks before anything is downloaded or started. */
async function open(path) {
  const name = nameOf(path);
  if (current) return busy();
  if (progress.has(WINE)) {
    return notify(WINE, name, 'Windows support is still being downloaded. Try again after that.');
  }
  try {
    support = await windowsSupport();
  } catch ({ message }) {
    return fail(WINE, `${esc(name)} did not open`, message);
  }
  if (support.installed) return ask(path);
  dialog(
    WINE,
    'Get support for Windows programs?',
    `${esc(name)} needs Wine, which is downloaded once: about ${formatBytes(support.download)}, and ${formatBytes(support.disk)} on the disk. ${HONEST}`,
    `${cancel}<button class="primary" ${on('windows:get', path)}>Download</button>`,
  );
}

async function ask(path) {
  const around = await lookAround(path).catch(() => null);
  const files = around?.files === 1 ? 'one more file' : `${around?.files} more files`;
  const folder = around
    ? ` Its folder “${esc(around.folder)}” holds ${files} (${formatBytes(around.size)}). A program that was unpacked often needs them. They are copied into the space.`
    : '';
  const open = around
    ? `<button ${on('windows:run', path)}>File Only</button><button class="primary" ${on('windows:run-whole', path)}>With Folder</button>`
    : `<button class="primary" ${on('windows:run', path)}>Open</button>`;
  dialog(
    WINE,
    `Open ${esc(nameOf(path))}?`,
    `It runs through Wine in a space of its own, which takes about 400 MB. It cannot see your files, but it can use the internet. Only open programs from makers you trust. ${HONEST}${folder}`,
    `${cancel}${open}`,
  );
}

/** Downloads Wine, and then goes on with the file that needed it, if there was one. */
async function get(path) {
  closeLayer();
  if (progress.has(WINE)) return;
  showProgress(WINE, 0);
  renderWindow('store');
  try {
    await getWindowsSupport((value) => showProgress(WINE, value));
    notify(WINE, 'Windows support is ready', 'Open an .exe or .msi file in Files.');
    if (path) ask(path);
  } catch ({ message }) {
    fail(WINE, 'Windows support was not installed', message);
  } finally {
    endProgress(WINE);
    readSupport();
  }
}

const waitingTitle = (name) => `Getting ${name} ready`;

async function run(path, whole = false) {
  if (current) return busy();
  const name = nameOf(path);
  const mine = { name, id: null, stopped: false };
  current = mine;
  closeLayer();
  dialog(
    WINE,
    esc(waitingTitle(name)),
    'Wine makes a space for it. This can take a few minutes on a slow computer. Its window opens by itself.',
    `<button ${on('windows:stop')}>Stop</button><button class="primary" ${on('layer:close')}>Hide</button>`,
  );
  try {
    const { installer, programs } = await runInstaller(path, whole);
    const [first, ...others] = programs;
    const names = others.length ? `${first.name} and ${others.length} more` : first.name;
    notify(
      first.id,
      names,
      `${installer ? 'Installed' : 'Added'}. Find it in the dock and in Apps.`,
    );
  } catch ({ message }) {
    if (!mine.stopped) fail(WINE, `${esc(name)} did not work`, message);
  } finally {
    current = null;
  }
}

function onStep({ step, id }) {
  if (current) current.id = id;
  // From here on the program shows its own window.
  if (current && step !== 'prepare' && isShown(waitingTitle(current.name))) closeLayer();
}

const busy = () =>
  dialog(
    WINE,
    `${esc(current.name)} is still open`,
    'Only one installer can run at a time. Finish it first. If it hangs, you can stop it.',
    `<button ${on('windows:stop')}>Stop It</button><button class="primary" ${on('layer:close')}>OK</button>`,
  );

function stop() {
  closeLayer();
  if (!current?.id) return;
  current.stopped = true;
  stopProgram(current.id).catch(({ message }) =>
    fail(WINE, `${esc(current?.name ?? 'It')} was not stopped`, message),
  );
}

/** For a program that was closed but goes on without a window. */
function askRestart(id) {
  const { name, with: others = [] } = findApp(id) ?? {};
  const shared = others.length
    ? ` This can also be ${esc(others.join(' or '))}: programs of one installer cannot be open at the same time yet.`
    : '';
  dialog(
    id,
    `${esc(name ?? 'This program')} is still running`,
    `Something in its space is still open or works without a window.${shared} Stopping it loses what was not saved.`,
    `${cancel}<button class="primary" ${on('windows:restart', id)}>Stop and Open</button>`,
  );
}

async function restart(id) {
  closeLayer();
  try {
    await stopProgram(id);
  } catch ({ message }) {
    return fail(id, 'This did not work', message);
  }
  startApp(id);
}

/** The Microsoft Store installs nothing here, but the maker of an app often has an installer. */
async function toMaker(id) {
  const app = findApp(id);
  const title = `Get ${app.name} from its maker`;
  const text = `The Microsoft Store does not install apps here. Download the Windows installer from the maker, then open it in Files. ${HONEST}`;
  dialog(WINE, esc(title), text, `<button ${on('layer:close')}>OK</button>`);
  const page = await realStores.then(({ makerPage }) => makerPage(id)).catch(() => null);
  if (!page || !isShown(title)) return;
  dialog(
    WINE,
    esc(title),
    `${text} Its website is ${esc(new URL(page).hostname)}.`,
    `${cancel}<button class="primary" ${on('windows:page', page)}>Open Website</button>`,
  );
}

function openPage(page) {
  closeLayer();
  call('web.open', page, false).catch(({ message }) =>
    fail(WINE, 'The website did not open', message),
  );
}

/* ---------- Wine itself, in the Store ---------- */

export async function readSupport() {
  support = await windowsSupport().catch(() => null);
  renderWindow('store');
}

export function supportRow() {
  if (!support) return '';
  const { installed, version, download } = support;
  const state = installed
    ? `Installed${version ? ` · Wine ${esc(version)}` : ''}`
    : `Not installed · about ${formatBytes(download)}`;
  const button = progress.has(WINE)
    ? `<span class="progress-ring" data-progress="${WINE}" style="--done:${progress.get(WINE)}%" role="progressbar" aria-label="Installing"></span>`
    : installed
      ? `<button class="get" ${on('windows:remove-ask')}>Remove</button>`
      : `<button class="get" ${on('windows:get')} aria-label="Get Windows support">Get</button>`;
  return `<article class="store-row"><span class="way-icon">${symbol('windowsApp')}</span><div><b>Windows support</b><span>Opens .exe and .msi files from Files, through Wine</span><small class="rating">${state}</small></div>${button}</article>`;
}

const askRemove = () =>
  dialog(
    WINE,
    'Remove Windows support?',
    'Windows programs stay on the disk with their documents, but they cannot open until you get it again.',
    `${cancel}<button class="primary" ${on('windows:remove')}>Remove</button>`,
  );

async function remove() {
  closeLayer();
  try {
    await removeWindowsSupport();
  } catch ({ message }) {
    fail(WINE, 'Windows support was not removed', message);
  }
  readSupport();
}

export function initWindowsPrograms() {
  onInstallerStep(onStep);
  registerActions({
    'windows:open': open,
    'windows:get': get,
    'windows:run': (path) => run(path),
    'windows:run-whole': (path) => run(path, true),
    'windows:stop': stop,
    'windows:restart': restart,
    'windows:maker': toMaker,
    'windows:page': openPage,
    'windows:remove-ask': askRemove,
    'windows:remove': remove,
    'app:running': askRestart,
  });
}
