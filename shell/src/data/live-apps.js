import { prefs, setPref } from '../core/prefs.js';

/**
 * Apps found in the real catalogs of other stores. Only the desktop app can search them, through
 * the window around the page (`host`). In a browser the Store shows its samples.
 */
const found = new Map();

export const canSearch = () => Boolean(globalThis.host?.searchStore);

const looks = {
  linux: { source: 'linux', glyph: 'apps', color: '#5b6472' },
  microsoft: { source: 'windows', glyph: 'apps', color: '#1b7bd0' },
  apple: { source: 'apple', glyph: 'apps', color: '#7a8290' },
  android: { source: 'android', glyph: 'apps', color: '#2f9e62' },
  web: { source: 'web', glyph: 'browser', color: '#3a7bd5' },
};

/** Text from outside is never trusted as markup, even though the search cleans it already. */
const text = (value) => String(value ?? '').replace(/[<>"`]/g, '');

function accept(item) {
  const look = looks[item.store];
  if (!look || !/^[a-z]+-[A-Za-z0-9._-]+$/.test(item.id)) return [];
  const app = {
    ...look,
    id: item.id,
    store: item.store,
    way: item.way,
    name: text(item.name),
    maker: text(item.maker),
    about: [text(item.maker), text(item.about), text(item.price)].filter(Boolean).join(' · '),
    image: /^https:\/\/[^\s"'<>]+$/.test(item.image) ? item.image : null,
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
  (await globalThis.host.searchStore(store, words)).flatMap(accept);

export const otherVersions = async (id) =>
  (await globalThis.host.otherVersions(id)).flatMap(accept);

export const findLiveApp = (id) => found.get(id) ?? prefs.liveApps[id];

/** Keeps what an installed app needs, so it is still there after a restart. */
export function keepLiveApp(id) {
  const app = found.get(id);
  if (app) setPref('liveApps', { ...prefs.liveApps, [id]: app });
}
