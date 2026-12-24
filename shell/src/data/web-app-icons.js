/** The icon of each web app comes from its own site, once, and then it is on this computer. */
import { prefs, setPref } from '../core/prefs.js';
import { call } from '../core/system.js';
import { findIcons } from '../../../stores/web-icon.js';
import { webPictures } from '../../../stores/web-icons.js';
import { findApp } from './catalog.js';
import { fileUrl, realStores } from './live-apps.js';
import { isWebApp, storeId } from './store-ids.js';

const working = new Set();

async function fetchIcon(id) {
  const name = storeId(id);
  const [known] = webPictures[name] ?? [];
  if (known) {
    const file = await call('icons.keep', name, [known]).catch(() => null);
    if (file) return file;
  }
  // The address in our list is gone, so the site itself has to tell.
  const { fetchThroughSystem, webPage } = await realStores;
  const read = async (url) => (await fetchThroughSystem(url)).text();
  return call('icons.keep', name, await findIcons(webPage(id), read));
}

/** Gets what is missing, for example because there was no network when an app was installed. */
export async function keepWebIcons() {
  for (const id of prefs.installed) {
    if (!isWebApp(id) || prefs.liveApps[id]?.image?.startsWith('file:') || working.has(id))
      continue;
    working.add(id);
    const file = await fetchIcon(id).catch(() => null);
    working.delete(id);
    // It can be removed again meanwhile.
    if (!file || !prefs.installed.includes(id)) continue;
    const app = { ...(prefs.liveApps[id] ?? findApp(id)), image: fileUrl(file) };
    setPref('liveApps', { ...prefs.liveApps, [id]: app });
  }
}

globalThis.addEventListener?.('online', keepWebIcons);
