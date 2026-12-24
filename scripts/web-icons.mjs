/**
 * Looks for the icon of every web app in stores/web-apps.js and writes stores/web-icons.js, which
 * the Store shows before an app is installed. Says which sites give no good one, for `own` below.
 *
 * node scripts/web-icons.mjs [--check] [part of a name]
 *
 * With --check nothing is written, and it fails when an address in the list is gone.
 */
import { writeFile } from 'node:fs/promises';
import { inflateSync } from 'node:zlib';
import { findIcons } from '../stores/web-icon.js';
import { webApps, webId } from '../stores/web-apps.js';
import { webPictures } from '../stores/web-icons.js';

/** The makers' own pictures for sites that show no large icon, or only one for all their apps. */
const google = 'https://www.gstatic.com/images/branding/product';
const own = {
  'web-google-docs': `${google}/2x/docs_2020q4_96dp.png`,
  'web-google-sheets': `${google}/2x/sheets_2020q4_96dp.png`,
  'web-google-slides': `${google}/2x/slides_2020q4_96dp.png`,
  'web-google-forms': `${google}/2x/forms_2020q4_96dp.png`,
  'web-google-drive': `${google}/2x/drive_2020q4_96dp.png`,
  'web-microsoft-forms':
    'https://res.cdn.office.net/files/fabric-cdn-prod_20230815.002/assets/brand-icons/product/svg/forms_48x1.svg',
  'web-google-calendar': `${google}/2x/calendar_2020q4_96dp.png`,
  'web-google-meet': `${google}/2x/meet_2020q4_96dp.png`,
  'web-google-translate': `${google}/2x/translate_96dp.png`,
  'web-google-messages': `${google}/2x/messages_2022_96dp.png`,
  'web-google-photos': `${google}/2x/photos_96dp.png`,
  'web-google-gemini': `${google}logos/gemini_2025/v1/web-512dp/logo_gemini_2025_color_1x_web_512dp.png`,
  'web-gmail': `${google}/2x/gmail_2020q4_96dp.png`,
  'web-reddit': 'https://www.redditstatic.com/shreddit/assets/favicon/192x192.png',
  'web-canva': 'https://static.canva.com/static/images/apple-touch-152x152-1.png',
};

/** Several apps on one site, which has a single icon. The App Store has one for each. */
const shared = ['web-messenger', 'web-pages', 'web-numbers', 'web-keynote'];

const AGENT = 'Mozilla/5.0 (X11; Linux x86_64) UniversalOS/0.1';
const [flags, words] = [[], []];
for (const word of process.argv.slice(2)) (word.startsWith('--') ? flags : words).push(word);

async function get(url) {
  const answer = await fetch(url, {
    headers: { 'user-agent': AGENT, 'accept-language': 'en' },
    signal: AbortSignal.timeout(15_000),
  });
  if (!answer.ok) throw new Error(`${answer.status}`);
  return answer;
}

/** The corners of a PNG: true when none of them can be seen through. Unknown kinds say false. */
function fillsCorners(png) {
  const [width, height] = [png.readUInt32BE(16), png.readUInt32BE(20)];
  const [depth, color, , , laced] = png.subarray(24, 29);
  const chunks = { IDAT: [] };
  for (let at = 8; at + 8 < png.length;) {
    const size = png.readUInt32BE(at);
    const name = png.toString('latin1', at + 4, at + 8);
    const data = png.subarray(at + 8, at + 8 + size);
    if (name === 'IDAT') chunks.IDAT.push(data);
    else chunks[name] = data;
    at += size + 12;
  }
  if ([0, 2].includes(color) || (color === 3 && !chunks.tRNS)) return !chunks.tRNS;
  if (laced) return false;
  const channels = { 3: 1, 4: 2, 6: 4 }[color];
  const step = Math.max(1, (channels * depth) >> 3);
  const row = Math.ceil((width * channels * depth) / 8);
  const raw = inflateSync(Buffer.concat(chunks.IDAT));
  let last = Buffer.alloc(row);
  const rows = [];
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)];
    const line = Buffer.from(raw.subarray(y * (row + 1) + 1, (y + 1) * (row + 1)));
    for (let x = 0; x < row; x++) {
      const [a, b, c] = [line[x - step] ?? 0, last[x], last[x - step] ?? 0];
      const p = a + b - c;
      const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
      const guess = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      line[x] += [0, a, b, (a + b) >> 1, guess][filter];
    }
    if (y === 0 || y === height - 1) rows.push(line);
    last = line;
  }
  const alpha = (line, x) => {
    if (color !== 3) return line[(x + 1) * step - depth / 8];
    const place = (line[(x * depth) >> 3] >> (8 - depth - ((x * depth) & 7))) & ((1 << depth) - 1);
    return chunks.tRNS[place] ?? 255;
  };
  return rows.every((line) => alpha(line, 0) > 240 && alpha(line, width - 1) > 240);
}

/** What a file is: its kind, its side in points, and whether it covers a tile. */
function look(bytes) {
  const start = bytes.toString('latin1', 0, 12);
  if (start.startsWith('\x89PNG'))
    return { kind: 'png', side: bytes.readUInt32BE(16), full: fillsCorners(bytes) };
  if (start.startsWith('\xff\xd8')) return { kind: 'jpeg', side: 200, full: true };
  if (start.startsWith('RIFF') && start.endsWith('WEBP')) {
    const more = bytes.toString('latin1', 12, 16) === 'VP8X';
    return {
      kind: 'webp',
      side: more ? bytes.readUIntLE(24, 3) + 1 : 200,
      full: !more || !(bytes[20] & 16),
    };
  }
  if (bytes.readUInt32LE(0) === 0x10000)
    return {
      kind: 'ico',
      side: Math.max(...Array.from({ length: bytes[4] }, (_, i) => bytes[6 + 16 * i] || 256)),
      full: false,
    };
  if (/<svg/i.test(bytes.toString('utf8', 0, 2000))) return { kind: 'svg', side: 512, full: false };
  throw new Error('no picture');
}

async function fetchLook(url) {
  const answer = await get(url);
  if (/^same-/.test(answer.headers.get('cross-origin-resource-policy') ?? ''))
    throw new Error('only its own site may show this picture');
  return { url, ...look(Buffer.from(await answer.arrayBuffer())) };
}

/** The App Store answers about twenty questions in a minute. */
let last = Promise.resolve();
const pause = () => (last = last.then(() => new Promise((done) => setTimeout(done, 1500))));

/** The picture of the same app by the same maker in the App Store. */
async function fromAppStore(name, maker) {
  await pause();
  const query = new URLSearchParams({ term: name, entity: 'software', limit: '5', country: 'us' });
  const { results } = await (await get(`https://itunes.apple.com/search?${query}`)).json();
  const app = results.find(
    ({ trackName, sellerName, bundleId }) =>
      trackName.toLowerCase().includes(name.toLowerCase().split(' ').at(-1)) &&
      `${sellerName} ${bundleId}`.toLowerCase().includes(maker),
  );
  return app ? fetchLook(app.artworkUrl512) : null;
}

async function best([id, page, name, maker]) {
  if (own[id]) return fetchLook(own[id]);
  if (shared.includes(id)) return fromAppStore(name, maker);
  const read = async (url) => (await get(url)).text();
  const addresses = await findIcons(page, read).catch(() => findIcons(page, async () => ''));
  const icons = [];
  for (const url of addresses.slice(0, 8)) {
    const icon = await fetchLook(url).catch(() => null);
    if (icon?.side >= 100 && icon.full) return icon;
    if (icon) icons.push(icon);
  }
  // Pictures that do not fill the tile are small in it. The one of the phone app does fill it.
  const phone = await fromAppStore(name, maker).catch(() => null);
  return phone ?? icons.sort((a, b) => b.side - a.side)[0];
}

const list = webApps
  .map(([name, maker, page]) => [webId(name), page, name, maker])
  .filter(([id]) => words.every((word) => id.includes(word)));

if (flags.includes('--check')) {
  let gone = 0;
  for (const [id] of list) {
    const problem = webPictures[id]
      ? await fetchLook(webPictures[id][0]).then(
          () => '',
          ({ message }) => message,
        )
      : 'has no icon in the list';
    if (problem) gone++;
    if (problem) console.log(`${id}: ${problem}`);
  }
  console.log(`${list.length - gone} of ${list.length} icons are there`);
  process.exit(gone ? 1 : 0);
}

const pictures = { ...webPictures };
const work = [...list];
await Promise.all(
  Array.from({ length: 6 }, async () => {
    for (let one = work.shift(); one; one = work.shift()) {
      const [id] = one;
      const icon = await best(one).catch(({ message }) => ({ problem: message }));
      if (icon?.url) pictures[id] = [icon.url, icon.full ? 'full' : 'loose'];
      const state = icon?.url
        ? `${icon.side} ${icon.kind} ${icon.full ? 'full' : 'loose'}`
        : (icon?.problem ?? 'none');
      console.log(`${icon?.side >= 100 ? '  ' : '! '}${id}: ${state} ${icon?.url ?? ''}`);
    }
  }),
);
const rows = webApps
  .map(([name]) => webId(name))
  .filter((id) => pictures[id])
  .map((id) => `  '${id}': ['${pictures[id][0]}', '${pictures[id][1]}'],\n`);
await writeFile(
  new URL('../stores/web-icons.js', import.meta.url),
  `/**
 * Where the sites of stores/web-apps.js keep their icons, found by scripts/web-icons.mjs. "full"
 * pictures cover a tile, "loose" ones stand on it. No picture is copied into this project.
 */
export const webPictures = {
${rows.join('')}};
`,
);
