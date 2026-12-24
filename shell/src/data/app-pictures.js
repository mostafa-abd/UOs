/** Where the picture of an app comes from. The apps themselves bring it, and nothing is copied here. */
import { system } from '../core/system.js';
import { webPictures } from '../../../stores/web-icons.js';
import { flathubId, storeId } from './store-ids.js';

/** Pictures that did not load, until there is a network again. */
const missing = new Set();
globalThis.addEventListener?.('online', () => missing.clear());
export const pictureFailed = (url) => missing.add(url);

/** Flathub keeps the icon of every app at one address. */
const FLATHUB = 'https://dl.flathub.org/repo/appstream/x86_64/icons/128x128';

/**
 * The address of a picture, and whether it covers its tile (`full`) or stands on it. Samples get
 * theirs only on Universal OS, because a page in a browser should ask nobody.
 */
export function pictureOf(app) {
  const web = system && webPictures[storeId(app.id)];
  const linux = system && flathubId(app.id);
  const all = [
    app.image && { url: app.image, full: app.full ?? coversTile(app) },
    web && { url: web[0], full: web[1] === 'full' },
    linux && { url: `${FLATHUB}/${linux}.png`, full: false },
  ];
  return all.find((one) => one && !missing.has(one.url)) ?? null;
}

/** The App Store and Google Play show square pictures. Others bring a shape of their own. */
const coversTile = ({ store, image }) =>
  store === 'apple' || (store === 'android' && image.startsWith('https:'));

/** One of a few calm colors for an app that has none. The same name always gets the same one. */
const colors = [
  '#2f7de1',
  '#7a5bd6',
  '#c94f8e',
  '#d9583b',
  '#c98a1c',
  '#2f9e62',
  '#1a93a8',
  '#5b6472',
];
export function colorOf(name) {
  let sum = 7;
  for (const letter of String(name)) sum = (sum * 31 + letter.codePointAt(0)) >>> 0;
  return colors[sum % colors.length];
}
