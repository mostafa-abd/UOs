/**
 * Searches the real catalogs of other stores and says how each app could run here.
 * Runs in Node and in the desktop app. Nothing is installed or downloaded.
 *
 * A search sends the words and a country code to the store that is asked, and nothing else.
 * Looking for the Android version of an app asks the site of its maker and Google Play.
 */
import { similarApps, webApps, webId } from './web-apps.js';

const LIMIT = 12;
const TIME = 15_000;

/** Universal OS asks through a program next to the browser, because the page has no network. */
let request = (...args) => fetch(...args);
export const setFetch = (other) => (request = other);

/** What a store sends is shown on the screen, so it becomes plain, short text first. */
export const plain = (text, length = 80) => {
  const clean = String(text ?? '')
    .replace(/[\p{Cc}\p{Cf}]+/gu, ' ')
    .replace(/[<>"`]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  return clean.length > length ? `${clean.slice(0, length - 1).trimEnd()}…` : clean;
};

/** Pictures and pages only come from the store itself. */
export const safeUrl = (url, hosts) => {
  if (!URL.canParse(url)) return null;
  const { protocol, hostname, href } = new URL(url);
  const known = hosts.some((host) => hostname === host || hostname.endsWith(`.${host}`));
  return protocol === 'https:' && known && !/["'<>\s]/.test(href) ? href : null;
};

export async function ask(url, body) {
  const answer = await request(url, {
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

/** The name of a public site. Makers write it themselves, so it must not lead into the own network. */
export const siteOf = (url) => {
  if (!URL.canParse(url)) return null;
  const { hostname } = new URL(url);
  const local = /(^|\.)(localhost|local|internal|lan|home|arpa|test)$/.test(hostname);
  return /^([a-z0-9-]+\.)+[a-z][a-z0-9-]+$/.test(hostname) && !local ? hostname : null;
};

/* ---------- App Store: the public search of Apple ---------- */

export const appleApp = (kind) => (app) => ({
  id: `${kind}-${app.trackId}`,
  store: 'apple',
  way: kind,
  name: plain(app.trackName),
  maker: plain(app.artistName),
  about: plain(app.primaryGenreName),
  price: app.price ? plain(app.formattedPrice) : '',
  image: safeUrl(app.artworkUrl100, ['mzstatic.com']),
  page: safeUrl(app.trackViewUrl, ['apple.com']),
  bundle: plain(app.bundleId),
  site: siteOf(app.sellerUrl),
});

async function apple(words, country) {
  const url = (entity) =>
    `https://itunes.apple.com/search?${new URLSearchParams({ term: words, entity, country, limit: LIMIT })}`;
  // The same words in the other stores tell at once which apps have a version that runs here.
  const [phone, mac, ...others] = await Promise.all([
    ask(url('software')),
    ask(url('macSoftware')),
    ...['linux', 'microsoft'].map((store) => search(store, words, { country }).catch(() => [])),
  ]);
  const apps = [...phone.results.map(appleApp('iphone')), ...mac.results.map(appleApp('mac'))];
  return apps.map((app) => {
    const versions = [...others.flat().filter((other) => sameApp(app, other)), ...webVersion(app)];
    return { ...app, best: versions.sort(byEffort)[0]?.way ?? null };
  });
}

/* ---------- Microsoft Store: the catalog that winget reads ---------- */

const MICROSOFT = 'https://storeedgefd.dsx.mp.microsoft.com/v9.0';
/** Apps with these numbers are ordinary installers from the maker. The others are Store packages. */
export const isInstaller = (id) => id.startsWith('XP');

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

/** The website of the maker, as the Microsoft Store knows it. */
export async function makerSite(id) {
  const number = id.replace('microsoft-', '');
  if (!/^[A-Z0-9]{12,14}$/.test(number)) return null;
  const { Data } = await ask(`${MICROSOFT}/packageManifests/${number}`);
  const url = Data?.Versions?.[0]?.DefaultLocale?.PublisherUrl;
  const site = siteOf(url);
  return site && safeUrl(url, [site]);
}

/* ---------- Linux: Flathub ---------- */

async function linux(words) {
  const found = await ask('https://flathub.org/api/v2/search', { query: words, filters: [] });
  return flathubApps(found.hits).slice(0, LIMIT);
}

/** Volunteers package some programs, and Flathub says which ones come from the maker. */
export const flathubApps = (hits) =>
  hits
    .filter(({ app_id: id }) => /^[A-Za-z0-9._-]+$/.test(id))
    .map((app) => ({
      id: `linux-${app.app_id}`,
      store: 'linux',
      way: 'direct',
      name: plain(app.name),
      maker: plain(app.developer_name),
      about: plain(app.summary, 60),
      price: '',
      image: safeUrl(app.icon, ['flathub.org']),
      page: `https://flathub.org/apps/${app.app_id}`,
      verified: Boolean(app.verification_verified),
      installs: Number(app.installs_last_month) || 0,
    }));

/* ---------- Android: the pages of Google Play ---------- */

const entities = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };
export const withoutEntities = (text) =>
  text.replace(/&(?:#(\d{1,6})|#x([\da-f]{1,5})|(\w{2,6}));/gi, (all, number, hex, name) =>
    name
      ? (entities[name] ?? all)
      : String.fromCodePoint(Math.min(Number(number ?? `0x${hex}`), 0x10ffff)),
  );

/**
 * Google has no list for programs, so the cards of its page are read: picture, name and maker.
 * The cards of its front have the kind of the app or its rating in that place.
 */
export function playApps(page, hasMakers = true) {
  const apps = new Map();
  for (const part of page.split('href="/store/apps/details?id=').slice(1)) {
    const [, id] = /^([\w.]+)"/.exec(part) ?? [];
    if (!id || apps.has(id)) continue;
    const [name, next] = part
      .slice(part.indexOf('>') + 1, 20_000)
      .replace(/<(svg|button|script|i)\b.*?<\/\1>/gs, '')
      .split(/<[^>]*>/)
      .map((text) => text.trim())
      .filter(Boolean);
    const [image] = /https:\/\/play-lh\.googleusercontent\.com\/[\w-]+(?==s\d)/.exec(part) ?? [];
    if (!name || !image || (hasMakers && !next)) continue;
    const more = plain(withoutEntities(next ?? ''));
    apps.set(id, {
      id: `android-${id}`,
      store: 'android',
      way: 'container',
      name: plain(withoutEntities(name)),
      maker: hasMakers ? more : '',
      about: hasMakers || !/^[^\d$€£]+$/.test(more) ? '' : more,
      price: '',
      image: safeUrl(`${image}=s128`, ['googleusercontent.com']),
      page: `https://play.google.com/store/apps/details?id=${id}`,
    });
  }
  return [...apps.values()];
}

async function android(words, country) {
  const query = new URLSearchParams({ q: words, c: 'apps', hl: 'en', gl: country });
  return playApps(await read(`https://play.google.com/store/search?${query}`)).slice(0, LIMIT);
}

/* ---------- All stores ---------- */

export const stores = {
  linux: { name: 'Linux apps', find: linux },
  microsoft: { name: 'Microsoft Store', find: microsoft },
  apple: { name: 'App Store', find: apple },
  android: { name: 'Google Play', find: android },
};

/** Answers of the last minutes. Apple allows about 20 questions a minute. */
const answers = new Map();
const KEEP = 10 * 60_000;

/** Apps that were found, so a later question needs only their number. */
const seen = new Map();
export const findSeen = (id) => seen.get(id);

/** Asks every store anew. */
export const forget = () => answers.clear();

const keep = (map, key, value, most) => {
  map.delete(key);
  map.set(key, value);
  if (map.size > most) map.delete(map.keys().next().value);
};
/** An app that was on the screen can be asked for by its number alone. */
export const remember = (app) => keep(seen, app.id, app, 2000);

export async function search(store, query, { country = 'us' } = {}) {
  const words = String(query).trim().slice(0, 60);
  if (!Object.hasOwn(stores, store)) throw new Error(`Unknown store: ${store}`);
  if (words.length < 2) return [];
  const code = /^[a-z]{2}$/i.test(country) ? country.toLowerCase() : 'us';
  const key = `${store} ${code} ${words.toLowerCase()}`;
  const old = answers.get(key);
  if (old && Date.now() - old.time < KEEP) return old.apps;
  const apps = stores[store].find(words, code).then((list) => list.filter(({ name }) => name));
  keep(answers, key, { time: Date.now(), apps }, 60);
  try {
    (await apps).forEach(remember);
  } catch (error) {
    answers.delete(key);
    throw error;
  }
  return apps;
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
  const [first] = name.split(/\s?[-–—|:]\s/);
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

/** What runs on this computer alone comes first, and what needs another device comes last. */
const order = ['direct', 'web', 'wine', 'container', 'windowsSpace', 'phone', 'iphone', 'mac'];
const byEffort = (a, b) => order.indexOf(a.way) - order.indexOf(b.way);

/* ---------- Web ---------- */

function webVersion(app) {
  const makers = words(app.maker, legal);
  const found = webApps.find(
    ([name, maker]) => shortName(name) === shortName(app.name) && makers.includes(maker),
  );
  if (!found) return [];
  const [name, , page] = found;
  const about = 'Official website';
  return [
    { id: webId(name), store: 'web', way: 'web', name, maker: app.maker, about, price: '', page },
  ];
}

/* ---------- Android: what the maker says, checked in Google Play ---------- */

/** Reads at most this much of a page, because the other side decides how long it is. */
export async function read(url, { redirect = 'follow', most = 4_000_000 } = {}) {
  const answer = await request(url, { redirect, signal: AbortSignal.timeout(TIME / 2) });
  if (!answer.ok) throw new Error(`${new URL(url).hostname} answered ${answer.status}`);
  const decoder = new TextDecoder();
  let text = '';
  for await (const part of answer.body) {
    text += decoder.decode(part, { stream: true });
    if (text.length > most) throw new Error('The answer is too long');
  }
  return text;
}

const isPackage = (id) => /^[a-zA-Z]\w*(\.\w+)+$/.test(id);
/** Makers also list what they use for tests, and versions for televisions, watches and cars. */
const special =
  /(^|[._])(debug|internal|canary|alpha|beta|dev|develop|staging|qa|test|kiosk|tv|wear|automotive|enterprise|nightly|preview|twa)([._]|$)/i;

/** A site names its own Android apps in a file, so that links to it can open them. */
async function namedBySite(site) {
  if (!site) return [];
  const main = site.split('.').slice(/\.(com?|gov|net|org|edu)\.[a-z]{2}$/.test(site) ? -3 : -2);
  for (const host of new Set([site, main.join('.'), `www.${main.join('.')}`])) {
    try {
      const address = `https://${host}/.well-known/assetlinks.json`;
      const list = JSON.parse(await read(address, { redirect: 'error', most: 1_000_000 }));
      const ids = list
        .map(({ target }) => target?.package_name)
        .filter((id) => isPackage(id ?? ''));
      if (ids.length) return [...new Set(ids)].filter((id) => !special.test(id));
    } catch {
      // Many sites have no such file.
    }
  }
  return [];
}

async function playApp(id) {
  const page = `https://play.google.com/store/apps/details?id=${id}`;
  const text = await read(`${page}&hl=en`);
  const [, json] = /<script type="application\/ld\+json"[^>]*>(.*?)<\/script>/s.exec(text) ?? [];
  const { name, author, image } = JSON.parse(json);
  return {
    id: `android-${id}`,
    store: 'android',
    way: 'container',
    name: plain(name),
    maker: plain(author?.name),
    about: 'Google Play',
    price: '',
    image: safeUrl(image, ['googleusercontent.com']),
    page,
  };
}

async function androidVersion(app) {
  if (app.way !== 'iphone') return [];
  const named = await namedBySite(app.site);
  const name = shortName(app.name).split(' ');
  const likely = (id) => name.filter((word) => id.toLowerCase().includes(word)).length;
  const ids = named.sort((a, b) => likely(b) - likely(a)).slice(0, 5);
  if (isPackage(app.bundle ?? '') && !ids.includes(app.bundle)) ids.push(app.bundle);
  const found = (await Promise.allSettled(ids.map(playApp))).flatMap(({ value }) => value ?? []);
  const same = found.find((other) => shortName(other.name) === shortName(app.name));
  if (!same) return [];
  // The site of the maker vouches for the app. Without it, both stores have to name the same maker.
  const sure = named.includes(same.id.slice('android-'.length)) || sameApp(app, same);
  const warning = !sure
    ? `check that ${same.maker} is the right maker`
    : app.about === 'Finance'
      ? 'money apps often refuse other systems'
      : null;
  return [{ ...same, warning }];
}

/* ---------- All versions ---------- */

async function similarVersion(app) {
  if (!/^apple/i.test(app.maker)) return [];
  const [name, id] = similarApps[shortName(app.name)] ?? [];
  if (!name) return [];
  const found = (await search('linux', name)).find((other) => other.id === `linux-${id}`);
  return found ? [{ ...found, similar: true }] : [];
}

/** Versions of an app that run on this computer without another device, the easiest first. */
export async function otherVersions(app) {
  const others = ['linux', 'microsoft'].filter((store) => store !== app.store);
  const lists = await Promise.allSettled([
    ...others.map(async (store) =>
      (await search(store, shortName(app.name))).filter((other) => sameApp(app, other)).slice(0, 1),
    ),
    webVersion(app),
    androidVersion(app),
  ]);
  const found = lists.flatMap(({ value = [] }) => value);
  if (!found.length) found.push(...(await similarVersion(app).catch(() => [])));
  const versions = found.filter((other) => byEffort(other, app) < 0).sort(byEffort);
  versions.forEach(remember);
  return versions;
}
