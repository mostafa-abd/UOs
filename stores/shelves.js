/**
 * What the front of each store shows, and everything about one app: long text, pictures, size,
 * permissions. All of it comes from the public pages and lists of the stores, asked without an
 * account. Only the shell of Universal OS uses this, see shell/src/data/real-stores.js.
 */
import {
  appleApp,
  ask,
  findSeen,
  flathubApps,
  isInstaller,
  plain,
  playApps,
  read,
  remember,
  safeUrl,
  siteOf,
  withoutEntities,
} from './index.js';

const FLATHUB = 'https://flathub.org/api/v2';
const MICROSOFT = 'https://apps.microsoft.com/api';
/** How many apps one part of a list has. */
export const PART = 24;

/* ---------- Lists ---------- */

const flathub = (path) => async (part) => {
  const { hits, totalPages } = await ask(
    `${FLATHUB}/collection/${path}${path.includes('?') ? '&' : '?'}page=${part}&per_page=${PART}`,
  );
  return { apps: flathubApps(hits), more: part < totalPages };
};
const flathubKind = (name) => flathub(`category/${name}?sort_by=installs_last_month`);

const PICTURES = ['s-microsoft.com', 'microsoft.com', 'xboxlive.com'];
export const microsoftApps = (list) =>
  list
    .filter(({ productId }) => /^[a-z0-9]{12,14}$/i.test(productId))
    .map((app) => {
      const id = app.productId.toUpperCase();
      return {
        id: `microsoft-${id}`,
        store: 'microsoft',
        way: isInstaller(id) ? 'wine' : 'windowsSpace',
        name: plain(app.title),
        maker: plain(app.publisherName),
        about: plain(app.categories?.[0]),
        price: Number(app.price) > 0 ? plain(app.displayPrice) : '',
        image: safeUrl(app.iconUrl, PICTURES),
        page: `https://apps.microsoft.com/detail/${id}`,
        rating: Number(app.averageRating) || 0,
      };
    });

/** Ordinary installers come first, because only they can run here. */
const microsoft =
  (kind = 'AllProducts', list = 'TopFree') =>
  async (part, country) => {
    const query = new URLSearchParams({
      listName: list,
      pgNo: part,
      noItems: 48,
      filteredCategories: kind,
      mediaType: 'apps',
      gl: country,
      hl: 'en-us',
    });
    const { productsList, totalCount } = await ask(
      `${MICROSOFT}/Reco/GetComputedProductsList?${query}`,
    );
    const apps = microsoftApps(productsList ?? []);
    apps.sort((a, b) => Number(b.way === 'wine') - Number(a.way === 'wine'));
    return { apps, more: part * 48 < totalCount };
  };

const APPLE = ['mzstatic.com'];
/** The charts of Apple come in the form of a feed, which wraps every word. */
export const appleApps = (entries, kind) =>
  [entries ?? []].flat().map((app) => ({
    id: `${kind}-${app.id?.attributes?.['im:id']}`,
    store: 'apple',
    way: kind,
    name: plain(app['im:name']?.label),
    maker: plain(app['im:artist']?.label),
    about: plain(app.category?.attributes?.label),
    price: Number(app['im:price']?.attributes?.amount) ? plain(app['im:price'].label) : '',
    image: safeUrl(app['im:image']?.at(-1)?.label, APPLE),
    page: safeUrl(app.id?.label, ['apple.com']),
    bundle: plain(app.id?.attributes?.['im:bundleId']),
    site: null,
  }));
const apple =
  (kind, genre = '') =>
  async (_, country) => {
    const chart = kind === 'mac' ? 'topfreemacapps' : 'topfreeapplications';
    const { feed } = await ask(
      `https://itunes.apple.com/${country}/rss/${chart}/limit=48${genre && `/genre=${genre}`}/json`,
    );
    const apps = appleApps(feed.entry, kind).filter(({ id }) => /-\d+$/.test(id));
    return { apps, more: false };
  };

const play = (path) => async (_, country) => ({
  apps: playApps(await read(`https://play.google.com/store/${path}?hl=en&gl=${country}`), false),
  more: false,
});

/** The lists of each store. The first ones are on its front, and `kinds` are the categories. */
export const shelves = {
  linux: {
    front: {
      popular: ['Popular', flathub('popular')],
      trending: ['On the rise', flathub('trending')],
      new: ['New', flathub('recently-added')],
    },
    kinds: {
      audiovideo: ['Music & Video', flathubKind('audiovideo')],
      graphics: ['Graphics', flathubKind('graphics')],
      office: ['Office', flathubKind('office')],
      network: ['Internet', flathubKind('network')],
      game: ['Games', flathubKind('game')],
      education: ['Education', flathubKind('education')],
      science: ['Science', flathubKind('science')],
      development: ['Development', flathubKind('development')],
      utility: ['Utilities', flathubKind('utility')],
      system: ['System', flathubKind('system')],
      updated: ['Just updated', flathub('recently-updated')],
    },
  },
  microsoft: {
    front: { popular: ['Popular', microsoft()] },
    kinds: {
      productivity: ['Productivity', microsoft('Productivity')],
      media: ['Photo & Video', microsoft('Photo & video')],
      music: ['Music', microsoft('Music')],
      social: ['Social', microsoft('Social')],
      education: ['Education', microsoft('Education')],
      development: ['Developer Tools', microsoft('Developer tools')],
      utilities: ['Utilities', microsoft('Utilities & tools')],
      security: ['Security', microsoft('Security')],
      paid: ['Paid', microsoft('AllProducts', 'TopPaid')],
    },
  },
  apple: {
    front: {
      phone: ['Popular on iPhone', apple('iphone')],
      mac: ['Popular on Mac', apple('mac')],
    },
    kinds: {
      photo: ['Photo & Video', apple('iphone', 6008)],
      social: ['Social', apple('iphone', 6005)],
      productivity: ['Productivity', apple('iphone', 6007)],
      music: ['Music', apple('iphone', 6011)],
      entertainment: ['Entertainment', apple('iphone', 6016)],
      education: ['Education', apple('iphone', 6017)],
      games: ['Games', apple('iphone', 6014)],
      utilities: ['Utilities', apple('iphone', 6002)],
    },
  },
  android: {
    front: { popular: ['Popular', play('apps')] },
    kinds: {
      social: ['Social', play('apps/category/SOCIAL')],
      communication: ['Communication', play('apps/category/COMMUNICATION')],
      productivity: ['Productivity', play('apps/category/PRODUCTIVITY')],
      photo: ['Photography', play('apps/category/PHOTOGRAPHY')],
      video: ['Video', play('apps/category/VIDEO_PLAYERS')],
      education: ['Education', play('apps/category/EDUCATION')],
      games: ['Games', play('games')],
      tools: ['Tools', play('apps/category/TOOLS')],
    },
  },
};

const lists = new Map();
const KEEP = 30 * 60_000;

/** One part of a list: { apps, more }. Answers are kept for half an hour. */
export async function shelf(store, name, { part = 1, country = 'us' } = {}) {
  const [, load] = shelves[store]?.front[name] ?? shelves[store]?.kinds[name] ?? [];
  if (!load) throw new Error(`Unknown list: ${store} ${name}`);
  const code = /^[a-z]{2}$/i.test(country) ? country.toLowerCase() : 'us';
  const key = `${store} ${name} ${part} ${code}`;
  const old = lists.get(key);
  if (old && Date.now() - old.time < KEEP) return old.answer;
  const { apps, more } = await load(part, code);
  const answer = { apps: apps.filter((app) => app.name), more };
  answer.apps.forEach(remember);
  lists.set(key, { time: Date.now(), answer });
  if (lists.size > 60) lists.delete(lists.keys().next().value);
  return answer;
}

/* ---------- One app ---------- */

/** The text of a page in paragraphs, without its markup. */
export function paragraphs(html, most = 30) {
  return withoutEntities(
    String(html ?? '')
      .replace(/<li\b[^>]*>/gi, '\n• ')
      .replace(/<(br|\/?(p|ul|ol|h\d|div))\b[^>]*>/gi, '\n')
      .replace(/<[^>]*>/g, ''),
  )
    .split(/\n+/)
    .map((line) => plain(line, 1200))
    .filter((line) => line && !/^[-–—_=*•\s]+$/.test(line))
    .slice(0, most);
}

const day = (seconds) => (Number(seconds) > 0 ? Number(seconds) * 1000 : null);
const bytes = (value) => (Number(value) > 0 ? Number(value) : null);
const list = (urls, hosts) => urls.map((url) => safeUrl(url, hosts)).filter(Boolean);
const settled = async (promise) => promise.catch(() => null);

async function linuxDetails(id) {
  const name = id.slice('linux-'.length);
  const [about, sizes, stats, check] = await Promise.all([
    ask(`${FLATHUB}/appstream/${name}`),
    settled(ask(`${FLATHUB}/summary/${name}`)),
    settled(ask(`${FLATHUB}/stats/${name}`)),
    settled(ask(`${FLATHUB}/verification/${name}/status`)),
  ]);
  const homepage = about.urls?.homepage;
  const [release] = about.releases ?? [];
  // The biggest picture that is not bigger than the window.
  const picture = ({ sizes: all = [] }) =>
    [...all].sort((a, b) => b.width - a.width).find(({ width }) => width <= 1300)?.src ??
    all[0]?.src;
  return {
    app: flathubApps([
      { ...about, app_id: name, ...{ verification_verified: check?.verified } },
    ])[0],
    summary: plain(about.summary, 160),
    text: paragraphs(about.description?.replace(/\s+/g, ' ')),
    images: list((about.screenshots ?? []).map(picture), ['flathub.org']),
    version: plain(release?.version, 30),
    updated: day(sizes?.timestamp ?? release?.timestamp),
    license: plain(about.project_license, 80),
    isFree: Boolean(about.is_free_license),
    site: siteOf(homepage) && safeUrl(homepage, [siteOf(homepage)]),
    download: bytes(sizes?.download_size),
    disk: bytes(sizes?.installed_size),
    installs: Number(stats?.installs_last_month) || 0,
    verified: Boolean(check?.verified),
    permissions: sizes?.metadata?.permissions ?? null,
    // What an app needs cannot always be told, for example when it was left by its makers.
    warning: about.is_eol ? 'Its makers have stopped working on it.' : '',
  };
}

async function microsoftDetails(id, country) {
  const number = id.slice('microsoft-'.length);
  const query = `market=${country.toUpperCase()}&locale=en-us&deviceFamily=Windows.Desktop`;
  const { Payload: about } = await ask(
    `https://storeedgefd.dsx.mp.microsoft.com/v9.0/products/${number}?${query}`,
  );
  const pictures = (kind) =>
    (about.Images ?? []).filter(({ ImageType }) => ImageType?.toLowerCase() === kind);
  const site = siteOf(about.AppWebsiteUrl);
  return {
    app: microsoftApps([
      {
        productId: number,
        title: about.Title,
        publisherName: about.PublisherName,
        categories: about.Categories,
        displayPrice: about.DisplayPrice,
        price: about.Price,
        iconUrl: pictures('logo')[0]?.Url,
        averageRating: about.AverageRating,
      },
    ])[0],
    summary: plain(about.ShortDescription, 160),
    text: paragraphs(about.Description),
    images: list(
      pictures('screenshot').map(({ Url }) => Url),
      PICTURES,
    ).slice(0, 8),
    site: site && safeUrl(about.AppWebsiteUrl, [site]),
    updated: Date.parse(about.LastUpdateDateUtc) || null,
    disk: bytes(about.ApproximateSizeInBytes),
    rating: { value: Number(about.AverageRating) || 0, count: Number(about.RatingCount) || 0 },
    price: Number(about.Price) > 0 ? plain(about.DisplayPrice) : '',
  };
}

async function appleDetails(id, country) {
  const number = id.replace(/^\w+-/, '');
  const { results } = await ask(`https://itunes.apple.com/lookup?id=${number}&country=${country}`);
  const [about] = results;
  if (!about) throw new Error('The App Store does not have this app in your country');
  return {
    app: appleApp(id.startsWith('mac-') ? 'mac' : 'iphone')(about),
    summary: plain(about.primaryGenreName),
    text: paragraphs(about.description),
    images: list(
      about.screenshotUrls?.length ? about.screenshotUrls : (about.ipadScreenshotUrls ?? []),
      APPLE,
    ).slice(0, 8),
    version: plain(about.version, 30),
    updated: Date.parse(about.currentVersionReleaseDate) || null,
    site: siteOf(about.sellerUrl) && safeUrl(about.sellerUrl, [siteOf(about.sellerUrl)]),
    rating: { value: about.averageUserRating || 0, count: about.userRatingCount || 0 },
    price: about.price ? plain(about.formattedPrice) : '',
  };
}

async function androidDetails(id, country) {
  const name = id.slice('android-'.length);
  const page = `https://play.google.com/store/apps/details?id=${name}`;
  // Google Play has no page for itself or for apps from elsewhere, such as F-Droid.
  const text = await read(`${page}&hl=en&gl=${country}`).catch((error) => {
    if (error.status !== 404) throw error;
  });
  if (text === undefined) return null;
  const [, json] = /<script type="application\/ld\+json"[^>]*>(.*?)<\/script>/s.exec(text) ?? [];
  const about = JSON.parse(json ?? 'null');
  if (!about) throw new Error('Google Play does not have this app');
  const [, long] = /data-g-id="description"[^>]*>(.*?)<\/div>/s.exec(text) ?? [];
  const shots = [...text.matchAll(/<img src="(https:\/\/play-lh[^"=]+)=w\d+-h\d+[^>]*Screenshot/g)];
  const site = siteOf(about.author?.url);
  return {
    app: {
      id,
      store: 'android',
      way: 'container',
      name: plain(about.name),
      maker: plain(about.author?.name),
      about: '',
      price: '',
      image: safeUrl(`${about.image}=s128`, ['googleusercontent.com']),
      page,
    },
    summary: plain(about.description, 160),
    text: paragraphs(long ?? about.description),
    images: list(
      [...new Set(shots.map(([, url]) => `${url}=h720`))],
      ['googleusercontent.com'],
    ).slice(0, 8),
    site: site && safeUrl(about.author.url, [site]),
    rating: {
      value: Number(about.aggregateRating?.ratingValue) || 0,
      count: Number(about.aggregateRating?.ratingCount) || 0,
    },
    price: Number(about.offers?.[0]?.price)
      ? plain(`${about.offers[0].price} ${about.offers[0].priceCurrency}`)
      : '',
  };
}

const ways = {
  linux: linuxDetails,
  microsoft: microsoftDetails,
  iphone: appleDetails,
  mac: appleDetails,
  android: androidDetails,
};
const pages = new Map();

/** Everything a store says about one app, or null for an app that no store knows. */
export async function details(id, { country = 'us' } = {}) {
  const load = ways[id.slice(0, id.indexOf('-'))];
  if (!load) return null;
  const old = pages.get(id);
  if (old && Date.now() - old.time < KEEP) return old.page;
  const code = /^[a-z]{2}$/i.test(country) ? country.toLowerCase() : 'us';
  const page = await load(id, code);
  if (!page) return null;
  // The search knows more about some apps, such as the version that runs here.
  page.app = { ...findSeen(id), ...page.app };
  remember(page.app);
  pages.set(id, { time: Date.now(), page });
  if (pages.size > 100) pages.delete(pages.keys().next().value);
  return page;
}
