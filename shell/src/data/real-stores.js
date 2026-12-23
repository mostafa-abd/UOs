/**
 * The search of stores/ inside the page, for Universal OS itself. The page has no network, so
 * the program next to the browser asks the stores. Only loaded there, see live-apps.js.
 */
import { call } from '../core/system.js';
import { findSeen, makerSite, otherVersions, search, setFetch } from '../../../stores/index.js';
import { webApps, webId } from '../../../stores/web-apps.js';
import { storeId } from './store-ids.js';

const OFFLINE = 'There is no internet connection';
let offline = false;

/** Answers like `fetch`, as far as stores/ uses it. */
export async function fetchThroughSystem(url, { redirect = 'follow', body } = {}) {
  try {
    const { status, text } = await call('web.fetch', String(url), { redirect, body });
    offline = false;
    if (!(status >= 200 && status <= 599)) throw new Error('The store did not answer');
    const empty = [204, 205, 304].includes(status);
    return new Response(empty ? null : text, { status });
  } catch (error) {
    if (error.message === OFFLINE) offline = true;
    throw error;
  }
}
setFetch(fetchThroughSystem);

const country = () => {
  try {
    return new Intl.Locale(navigator.language).region ?? 'us';
  } catch {
    return 'us';
  }
};

export const searchStore = (store, words) => search(store, words, { country: country() });

/** Samples of the catalog that Flathub has under the same name, but for another system here. */
const linuxVersions = { tg: ['Telegram', 'linux-org.telegram.desktop'] };

export async function versionsOf(id) {
  offline = false;
  const seen = findSeen(storeId(id));
  const [name, linux] = linuxVersions[id] ?? [];
  const found = seen
    ? await otherVersions(seen)
    : name
      ? (await search('linux', name)).filter((app) => app.id === linux)
      : [];
  // Stores that do not answer are left out, but without a network "none" would be wrong.
  if (!found.length && offline) throw new Error(OFFLINE);
  return found;
}

/** Where the makers of the samples offer their installers. */
const makers = {
  npp: 'https://notepad-plus-plus.org/downloads/',
  '7z': 'https://www.7-zip.org/download.html',
};

/** The website of a maker, or null when the store does not know it. */
export const makerPage = async (id) => makers[id] ?? makerSite(id);

/** Every official web app. When two names lead to the same site, the first one is enough. */
export const webCatalog = webApps
  .filter(([, , page], i) => webApps.findIndex((other) => other[2] === page) === i)
  .map(([name, , page]) => ({
    id: webId(name),
    store: 'web',
    way: 'web',
    name,
    page,
    about: `Official website · ${new URL(page).hostname.replace('www.', '')}`,
  }));

const pages = new Map(webApps.map(([name, , page]) => [webId(name), page]));

/** The address of a web app. Only addresses from our own list are ever opened. */
export const webPage = (id) => pages.get(storeId(id)) ?? null;
