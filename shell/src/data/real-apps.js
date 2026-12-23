/** Apps that are really installed on this computer. Only used on Universal OS itself. */
import { prefs, setPref } from '../core/prefs.js';
import { call, onSystem, system } from '../core/system.js';
import { findApp } from './catalog.js';
import { fromComputer, realStores } from './live-apps.js';
import { flathubId, isWebApp } from './store-ids.js';

/** Built-in apps that are programs of their own and not a part of the page. */
const programs = ['browser', 'terminal'];

/** Real apps have windows of their own, outside the page. */
export const isReal = (id) =>
  Boolean(system) && (programs.includes(id) || prefs.installed.includes(id));

/** Starts an app. Fails with a reason that can be shown. */
export async function openApp(id) {
  if (!system) throw new Error('Apps only start on Universal OS');
  if (programs.includes(id)) return call('apps.launch', id);
  if (isWebApp(id)) {
    const page = (await realStores).webPage(id);
    if (!page) throw new Error('The address of this app is not known');
    return call('web.open', page, true);
  }
  const name = flathubId(id);
  if (!name) throw new Error('Apps of this system cannot start in this version yet');
  return call('apps.launch', name);
}

/** Shows exactly the apps that are there: new ones appear, and removed ones disappear. */
export async function syncApps() {
  const [list, { webPage }] = await Promise.all([call('apps.list'), realStores]);
  const real = new Map(list.map(fromComputer).map((app) => [app.id, app]));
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

if (system) syncApps().catch((error) => console.error('The apps are not known:', error));
