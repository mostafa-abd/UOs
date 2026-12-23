import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { shellId } from './store-ids.js';

/**
 * Apps found in the real catalogs of other stores. The desktop app searches them through the
 * window around the page (`host`), and Universal OS inside the page. In a browser the Store shows
 * its samples.
 */
const found = new Map();

/** The search and the list of web apps, on Universal OS only. */
export const realStores = system && import('./real-stores.js');

export const canSearch = () => Boolean(system ?? globalThis.host?.searchStore);

const looks = {
  linux: { source: 'linux', glyph: 'apps', color: '#5b6472' },
  microsoft: { source: 'windows', glyph: 'apps', color: '#1b7bd0' },
  apple: { source: 'apple', glyph: 'apps', color: '#7a8290' },
  android: { source: 'android', glyph: 'apps', color: '#2f9e62' },
  web: { source: 'web', glyph: 'browser', color: '#3a7bd5' },
};

/** Text from outside is never trusted as markup, even though the search cleans it already. */
const text = (value) => String(value ?? '').replace(/[<>"`]/g, '');

/** Takes an app from a store. On Universal OS a sample and the real app have the same name. */
export function accept(item) {
  const look = looks[item.store];
  if (!look || !/^[a-z]+-[A-Za-z0-9._-]+$/.test(item.id)) return [];
  const app = {
    ...look,
    id: system ? shellId(item.id) : item.id,
    store: item.store,
    way: item.way,
    name: text(item.name),
    maker: text(item.maker),
    about: [text(item.maker), text(item.about), text(item.price)].filter(Boolean).join(' · '),
    image: /^https:\/\/[^\s"'<>]+$/.test(item.image) ? item.image : null,
    // Only for the web apps of our own list. The windows of an app are known by it.
    ...(item.store === 'web' && { page: item.page }),
    memory: { windowsSpace: 8, container: 4 }[item.way] ?? 2,
    limits: item.warning ? text(item.warning) : undefined,
    best: item.best ?? null,
    similar: Boolean(item.similar),
    live: true,
  };
  found.set(app.id, app);
  return [app];
}

export const searchStore = async (store, words) =>
  (system
    ? await (await realStores).searchStore(store, words)
    : await globalThis.host.searchStore(store, words)
  ).flatMap(accept);

export const otherVersions = async (id) =>
  (system
    ? await (await realStores).versionsOf(id)
    : await globalThis.host.otherVersions(id)
  ).flatMap(accept);

const fileUrl = (path) => `file://${path.split('/').map(encodeURIComponent).join('/')}`;

/** An app that is installed on this computer, with the name and icon it brought along. */
export const fromComputer = ({ id, name, about, icon, window }) => ({
  ...looks.linux,
  id: shellId(`linux-${id}`),
  store: 'linux',
  name: text(name),
  about: text(about),
  image: icon ? fileUrl(icon) : null,
  window: window ?? null,
  memory: 2,
  live: true,
});

export const findLiveApp = (id) => prefs.liveApps[id] ?? found.get(id);

/** Keeps what an installed app needs, so it is still there after a restart. */
export function keepLiveApp(id) {
  const app = found.get(id);
  if (app) setPref('liveApps', { ...prefs.liveApps, [id]: app });
}
