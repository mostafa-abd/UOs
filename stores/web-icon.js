/**
 * Finds the icon that a site has for its app: in its manifest, or among the links of its page. Runs
 * in Node for scripts/web-icons.mjs and inside the shell, which has no network of its own.
 */
/** An address of the public web: a name and no number, no port, and nothing in the own network. */
export function isPublic(address) {
  if (!URL.canParse(address)) return false;
  const { protocol, hostname, port, username, password } = new URL(address);
  const local = /(^|\.)(localhost|local|internal|lan|home|arpa|test)$/.test(hostname);
  return (
    protocol === 'https:' &&
    !port &&
    !username &&
    !password &&
    !local &&
    /^([a-z0-9-]+\.)+[a-z][a-z0-9-]+$/.test(hostname)
  );
}

const attributes = (tag) =>
  Object.fromEntries(
    [...tag.matchAll(/([a-z-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/gi)].map(
      ([, name, a, b, c]) => [name.toLowerCase(), (a ?? b ?? c).replaceAll('&amp;', '&')],
    ),
  );

/** The largest side in "96x96 192x192". A drawing has every size. */
const sizeOf = (sizes, address) =>
  /any/i.test(sizes ?? '') || /\.svg(\?|$)/i.test(address)
    ? 512
    : Math.max(0, ...[...String(sizes ?? '').matchAll(/(\d+)x\d+/gi)].map(([, side]) => +side));

const absolute = (address, base) => {
  if (!address || !URL.canParse(address, base)) return null;
  const { href } = new URL(address, base);
  return isPublic(href) && !/["'<>\s]/.test(href) ? href : null;
};

/** What a page says about its icons: { url, size, kind }, and the address of its manifest. */
export function iconsInPage(html, page) {
  const icons = [];
  let manifest = null;
  const base = absolute(attributes(/<base\s[^>]*>/i.exec(html)?.[0] ?? '').href, page) ?? page;
  for (const [tag] of html.matchAll(/<link\s[^>]*>/gi)) {
    const { rel = '', href, sizes } = attributes(tag);
    const url = absolute(href, base);
    if (!url) continue;
    if (/^manifest$/i.test(rel.trim())) manifest ??= url;
    else if (/apple-touch-icon/i.test(rel))
      icons.push({ url, kind: 'apple', size: sizeOf(sizes, url) || 180 });
    else if (/(^|\s)icon(\s|$)/i.test(rel))
      icons.push({ url, kind: 'icon', size: sizeOf(sizes, url) || 32 });
  }
  return { icons, manifest };
}

export function iconsInManifest(text, address) {
  const { icons } = JSON.parse(text);
  return (Array.isArray(icons) ? icons : []).flatMap(({ src, sizes, purpose = 'any' }) => {
    const url = absolute(src, address);
    if (!url || /monochrome/i.test(purpose)) return [];
    return [
      { url, kind: /maskable/i.test(purpose) ? 'maskable' : 'app', size: sizeOf(sizes, url) || 48 },
    ];
  });
}

/**
 * The best one first. A touch icon is made to fill a tile like ours, a maskable one nearly so. Below
 * 100 points nothing looks good on a tile, so there the size decides.
 */
export function sortIcons(icons) {
  const kinds = { apple: 4, maskable: 3, app: 2, icon: 1 };
  const worth = ({ kind, size }) =>
    (size >= 100 ? 1000 + kinds[kind] * 100 : 0) + Math.min(size, 512) / 8;
  const seen = new Set();
  return icons
    .toSorted((a, b) => worth(b) - worth(a))
    .filter(({ url }) => !seen.has(url) && seen.add(url));
}

/** Addresses of pictures for a web app. `read` fetches a text. */
export async function findIcons(page, read) {
  const found = iconsInPage(await read(page), page);
  const icons = [...found.icons];
  if (found.manifest)
    try {
      icons.push(...iconsInManifest(await read(found.manifest), found.manifest));
    } catch {
      // Without its manifest a site still has its links.
    }
  const { origin } = new URL(page);
  icons.push({ url: `${origin}/apple-touch-icon.png`, kind: 'apple', size: 99 });
  icons.push({ url: `${origin}/favicon.ico`, kind: 'icon', size: 1 });
  return sortIcons(icons).map(({ url }) => url);
}
