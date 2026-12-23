/** Apps that are really installed on this computer. Only used on Universal OS itself. */
import { prefs, setPref } from '../core/prefs.js';
import { call, onSystem, system } from '../core/system.js';
import { findApp } from './catalog.js';
import { fromComputer, fromWindows, realStores, WINDOWS_WINDOW } from './live-apps.js';
import { flathubId, isWebApp, isWindowsProgram } from './store-ids.js';

/** Built-in apps that are programs of their own and not a part of the page. */
const programs = ['browser', 'terminal'];

/** Wine at Flathub. It is only there after the first Windows program was opened. */
const WINE = 'org.winehq.Wine';

/** Real apps have windows of their own, outside the page. */
export const isReal = (id) =>
  Boolean(system) &&
  (programs.includes(id) || id === WINDOWS_WINDOW || prefs.installed.includes(id));

/** Starts an app. Fails with a reason that can be shown. */
export async function openApp(id) {
  if (!system) throw new Error('Apps only start on Universal OS');
  if (programs.includes(id)) return call('apps.launch', id);
  if (isWebApp(id)) {
    const page = (await realStores).webPage(id);
    if (!page) throw new Error('The address of this app is not known');
    return call('web.open', page, true);
  }
  if (isWindowsProgram(id)) {
    const answer = await call('wine.launch', id);
    if (!answer?.running) return answer;
    // It has no window, but two copies in one space would damage its settings.
    throw Object.assign(new Error('It is still working without a window'), { running: true });
  }
  const name = flathubId(id);
  if (!name) throw new Error('Apps of this system cannot start in this version yet');
  return call('apps.launch', name);
}

/** Shows exactly the apps that are there: new ones appear, and removed ones disappear. */
export async function syncApps() {
  const [list, windows, { webPage }] = await Promise.all([
    call('apps.list'),
    call('wine.list'),
    realStores,
  ]);
  const all = [...list.map(fromComputer), ...(windows ?? []).map(fromWindows)];
  const real = new Map(all.map((app) => [app.id, app]));
  const isKept = (id) => real.has(id) || (isWebApp(id) && webPage(id));
  const installed = [...new Set([...prefs.installed.filter(isKept), ...real.keys()])];
  const liveApps = {};
  for (const id of installed) {
    const app = real.get(id) ?? prefs.liveApps[id];
    if (app) liveApps[id] = app;
  }
  const now = JSON.stringify([installed, liveApps]);
  if (now === JSON.stringify([prefs.installed, prefs.liveApps])) return;
  // Both change at once, because the shell draws again after each change.
  prefs.liveApps = liveApps;
  setPref('installed', installed);
}

/** Listeners by the name of the app at Flathub, or "update". */
const working = new Map();
onSystem('progress', ({ id, percent }) => working.get(id)?.(percent));

async function follow(id, onProgress, work) {
  let last = 0;
  // Every part of an app can start from zero again. A bar that runs back only confuses.
  working.set(id, (percent) => {
    last = Math.max(last, percent);
    onProgress(last);
  });
  try {
    await work();
  } finally {
    working.delete(id);
  }
}

export async function installApp(id, onProgress) {
  if (isWebApp(id)) {
    if (!(await realStores).webPage(id)) throw new Error('The address of this app is not known');
    prefs.liveApps = { ...prefs.liveApps, [id]: findApp(id) };
    return setPref('installed', [...new Set([...prefs.installed, id])]);
  }
  const name = flathubId(id);
  if (!name) throw new Error('Apps of this system cannot be installed in this version yet');
  await follow(name, onProgress, () => call('apps.install', name));
  await syncApps();
}

export async function removeApp(id) {
  if (isWindowsProgram(id)) {
    await call('wine.remove', id);
    return syncApps();
  }
  if (!isWebApp(id)) {
    await call('apps.remove', flathubId(id));
    return syncApps();
  }
  setPref(
    'installed',
    prefs.installed.filter((other) => other !== id),
  );
  const rest = Object.entries(prefs.liveApps).filter(([other]) => other !== id);
  setPref('liveApps', Object.fromEntries(rest));
}

export async function updateApps(onProgress) {
  await follow('update', onProgress, () => call('apps.update'));
  await syncApps();
}

/* ---------- Windows programs ---------- */

/** Whether Wine is there, its version, and in bytes what it downloads and takes. */
export const windowsSupport = () => call('wine.status');
export const getWindowsSupport = (onProgress) => follow(WINE, onProgress, () => call('wine.setup'));
export const removeWindowsSupport = () => call('apps.remove', WINE);

/** The files in the folder around a program: { folder, files, size }, or null. */
export const lookAround = (path) => call('wine.look', path);
/**
 * Opens an .exe or .msi, and with `whole` also brings its folder. Answers with the programs that
 * came of it, when it is done.
 */
export async function runInstaller(path, whole = false) {
  try {
    return await call('wine.run', path, whole);
  } finally {
    await syncApps();
  }
}
/** Ends all that runs in the space of a program, or of an installer. */
export const stopProgram = (id) => call('wine.stop', id);
/** Hears about each step of an installer: { step, id }. */
export const onInstallerStep = (listener) =>
  onSystem('wine', (news) => news.step && listener(news));

onSystem('wine', ({ changed }) => changed && syncApps().catch(() => {}));

if (system) syncApps().catch((error) => console.error('The apps are not known:', error));
