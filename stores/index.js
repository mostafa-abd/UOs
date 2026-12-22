/**
 * Searches the real catalogs of other stores and says how each app could run here.
 * Runs in Node and in the desktop app. Nothing is installed or downloaded.
 *
 * A search sends the words and a country code to the store that is asked, and nothing else.
 */
const LIMIT = 12;
const TIME = 15_000;

/** What a store sends is shown on the screen, so it becomes plain, short text first. */
const plain = (text, length = 80) => {
  const clean = String(text ?? '')
    .replace(/[\p{Cc}\p{Cf}]+/gu, ' ')
    .replace(/[<>"`]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  return clean.length > length ? `${clean.slice(0, length - 1).trimEnd()}…` : clean;
};

/** Pictures and pages only come from the store itself. */
const safeUrl = (url, hosts) => {
  if (!URL.canParse(url)) return null;
  const { protocol, hostname, href } = new URL(url);
  const known = hosts.some((host) => hostname === host || hostname.endsWith(`.${host}`));
  return protocol === 'https:' && known && !/["'<>\s]/.test(href) ? href : null;
};

async function ask(url, body) {
  const answer = await fetch(url, {
    signal: AbortSignal.timeout(TIME),
    ...(body && {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
    }),
  });
  if (!answer.ok) throw new Error(`${new URL(url).hostname} answered ${answer.status}`);
  return answer.json();
}

/* ---------- App Store: the public search of Apple ---------- */

const appleApp = (kind) => (app) => ({
  id: `${kind}-${app.trackId}`,
  store: 'apple',
  way: kind,
  name: plain(app.trackName),
  maker: plain(app.artistName),
  about: plain(app.primaryGenreName),
  price: app.price ? plain(app.formattedPrice) : '',
  image: safeUrl(app.artworkUrl100, ['mzstatic.com']),
  page: safeUrl(app.trackViewUrl, ['apple.com']),
});

async function apple(words, country) {
  const url = (entity) =>
    `https://itunes.apple.com/search?${new URLSearchParams({ term: words, entity, country, limit: LIMIT })}`;
  const [phone, mac] = await Promise.all([ask(url('software')), ask(url('macSoftware'))]);
  return [...phone.results.map(appleApp('iphone')), ...mac.results.map(appleApp('mac'))];
}

/* ---------- Microsoft Store: the catalog that winget reads ---------- */

const MICROSOFT = 'https://storeedgefd.dsx.mp.microsoft.com/v9.0';
/** Apps with these numbers are ordinary installers from the maker. The others are Store packages. */
const isInstaller = (id) => id.startsWith('XP');

async function microsoft(words) {
  const found = await ask(`${MICROSOFT}/manifestSearch`, {
    Query: { KeyWord: words, MatchType: 'Substring' },
  });
  return (found.Data ?? [])
    .filter(({ PackageIdentifier }) => /^[A-Z0-9]{12,14}$/.test(PackageIdentifier))
    .slice(0, LIMIT)
    .map(({ PackageIdentifier: id, PackageName, Publisher }) => ({
      id: `microsoft-${id}`,
      store: 'microsoft',
      way: isInstaller(id) ? 'wine' : 'windowsSpace',
      name: plain(PackageName),
      maker: plain(Publisher),
      about: isInstaller(id) ? 'Installer from its maker' : 'Microsoft Store package',
      price: '',
      image: null,
      page: `https://apps.microsoft.com/detail/${id}`,
    }));
}

/** The maker's own installer and its checksum, for apps that have one. */
export async function installer(id) {
  const number = id.replace('microsoft-', '');
  if (!/^XP[A-Z0-9]{10,12}$/.test(number)) return null;
  const { Data } = await ask(`${MICROSOFT}/packageManifests/${number}`);
  const files = (Data?.Versions?.[0]?.Installers ?? []).filter(
    ({ InstallerUrl, InstallerSha256 }) =>
      URL.canParse(InstallerUrl) &&
      new URL(InstallerUrl).protocol === 'https:' &&
      /^[0-9a-f]{64}$/i.test(InstallerSha256),
  );
  const file = files.find(({ Architecture }) => Architecture === 'x64') ?? files[0];
  if (!file) return null;
  return {
    url: file.InstallerUrl,
    sha256: file.InstallerSha256.toLowerCase(),
    type: file.InstallerType,
    silent: file.InstallerSwitches?.Silent ?? null,
  };
}

/* ---------- Linux: Flathub ---------- */

async function linux(words) {
  const found = await ask('https://flathub.org/api/v2/search', { query: words, filters: [] });
  return found.hits
    .filter(({ app_id: id }) => /^[A-Za-z0-9._-]+$/.test(id))
    .slice(0, LIMIT)
    .map((app) => ({
      id: `linux-${app.app_id}`,
      store: 'linux',
      way: 'direct',
      name: plain(app.name),
      maker: plain(app.developer_name),
      // Volunteers package some programs, and Flathub says which ones come from the maker.
      about: `${plain(app.summary, 60)}${app.verification_verified ? '' : ' (packaged by volunteers)'}`,
      price: '',
      image: safeUrl(app.icon, ['flathub.org']),
      page: `https://flathub.org/apps/${app.app_id}`,
    }));
}

/* ---------- All stores ---------- */

export const stores = {
  linux: { name: 'Linux apps', find: linux },
  microsoft: { name: 'Microsoft Store', find: microsoft },
  apple: { name: 'App Store', find: apple },
};

export async function search(store, query, { country = 'us' } = {}) {
  const words = String(query).trim().slice(0, 60);
  if (!Object.hasOwn(stores, store)) throw new Error(`Unknown store: ${store}`);
  if (words.length < 2) return [];
  const code = /^[a-z]{2}$/i.test(country) ? country.toLowerCase() : 'us';
  return (await stores[store].find(words, code)).filter(({ name }) => name);
}

/* ---------- The same app in another store ---------- */

const fill =
  /\b(for (windows|mac|linux|desktop)|desktop|messenger|mobile|media player|browser|workplace|studio code|app|apps)\b/g;
const legal =
  /\b(inc|llc|ltd|limited|corp|corporation|company|co|gmbh|fz|ag|sa|bv|foundation|project|software|technologies|communications|et al)\b/g;
const words = (text, rest) =>
  text
    .toLowerCase()
    .replace(/\(.*?\)/g, ' ')
    .replace(/[^\p{L}\p{N}+ ]+/gu, ' ')
    .replace(rest, ' ')
    .split(' ')
    .filter(Boolean);

/** "Firefox: Private, Safe Browser" is Firefox. */
const shortName = (name) => {
  const [first] = name.split(/\s[-–—|]\s|:\s/);
  return words(first, fill).join(' ') || words(first, / {2}/g).join(' ');
};

/**
 * Two entries are the same app only if both the name and the maker agree. A name alone is not
 * enough, because anyone can publish an app with the name of another.
 */
export function sameApp(a, b) {
  const makers = new Set(words(a.maker, legal));
  return (
    shortName(a.name) === shortName(b.name) && words(b.maker, legal).some((w) => makers.has(w))
  );
}

/** The ways that cost least come first. */
const order = ['direct', 'wine', 'container', 'phone', 'iphone', 'mac', 'windowsSpace'];

/** Versions of an app in the other stores that run on this system, best way first. */
export async function otherVersions(app) {
  const others = ['linux', 'microsoft'].filter((store) => store !== app.store);
  const lists = await Promise.allSettled(others.map((store) => search(store, shortName(app.name))));
  const found = lists.flatMap(({ value = [] }) => value.find((other) => sameApp(app, other)) ?? []);
  return found
    .filter(({ way }) => order.indexOf(way) < order.indexOf(app.way))
    .sort((a, b) => order.indexOf(a.way) - order.indexOf(b.way));
}
