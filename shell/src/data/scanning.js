/** What a scanner can do, in the words of people, and what to ask the bridge for. */
import { pdfOf } from '../core/picture-pdf.js';
import { call, system } from '../core/system.js';
import { findHome } from './home-files.js';
import { addPicture, baseOf, bytesOf } from './picture-files.js';
import { placeOfKind } from './places.js';

/** Paper by its size in millimeters. The glass is often a little larger. */
export const papers = {
  whole: ['Everything on the glass'],
  a4: ['A4', 210, 297],
  letter: ['US Letter', 215.9, 279.4],
  a5: ['A5', 148, 210],
  photo: ['Photo, 10 × 15 cm', 102, 152],
  card: ['Card, such as an ID', 86, 54],
};
export const formats = { pdf: 'PDF', jpeg: 'JPEG picture', png: 'PNG picture' };

const words = [
  [100, 'Draft'],
  [150, 'Small file'],
  [200, 'Good for reading'],
  [300, 'Good for printing'],
  [600, 'For photos'],
];

/** The steps that make sense for people, out of the many that a scanner names. */
export function qualities(resolutions) {
  const nearest = (wanted) =>
    resolutions.reduce((a, b) => (Math.abs(b - wanted) < Math.abs(a - wanted) ? b : a));
  const steps = new Map();
  if (resolutions.length)
    for (const [wanted, name] of words) {
      const dpi = nearest(wanted);
      // A step that is far away has another meaning, so its name would be wrong.
      if (Math.abs(dpi - wanted) <= wanted * 0.2 && !steps.has(dpi)) steps.set(dpi, name);
    }
  if (!steps.size) return resolutions.map((dpi) => [dpi, `${dpi} dpi`]);
  return [...steps].map(([dpi, name]) => [dpi, `${name}, ${dpi} dpi`]);
}

/** Only paper that fits on the glass of this scanner. A centimeter more is still offered. */
export const papersFor = ({ width, height }) =>
  Object.entries(papers).filter(
    ([, [, wide, high]]) => !wide || !width || (wide <= width + 10 && high <= height + 10),
  );

/** The choice of last time, as far as this scanner can do it. */
export function settle(scanner, choice) {
  const has = (list, id) => list.some((one) => one.id === id);
  const steps = qualities(scanner.resolutions);
  const near = steps.reduce(
    (best, [dpi]) =>
      best && Math.abs(best - choice.resolution) <= Math.abs(dpi - choice.resolution) ? best : dpi,
    0,
  );
  return {
    source: has(scanner.sources, choice.source) ? choice.source : (scanner.sources[0]?.id ?? ''),
    mode: has(scanner.modes, choice.mode) ? choice.mode : (scanner.modes[0]?.id ?? ''),
    resolution: near,
    paper: papersFor(scanner).some(([id]) => id === choice.paper) ? choice.paper : 'whole',
    format: formats[choice.format] ? choice.format : 'pdf',
  };
}

/** What the bridge gets. It leaves out what the scanner does not name. */
export function wishFor(scanner, choice, name = '') {
  const { source, mode, resolution, paper, format } = settle(scanner, choice);
  const [, width, height] = papers[paper];
  return {
    format,
    folder: placeOfKind('scans'),
    ...(source && { source }),
    ...(mode && { mode }),
    ...(resolution && { resolution }),
    ...(width && {
      width: Math.min(width, scanner.width || width),
      height: Math.min(height, scanner.height || height),
    }),
    ...(name.trim() && { name: name.trim() }),
  };
}

const ENDINGS = /\.(?:pdf|jpe?g|png)$/i;

/** What was scanned before, the newest first. */
export async function oldScans() {
  if (!system) return [];
  const place = placeOfKind('scans');
  const [list] = await Promise.all([call('files.list', place).catch(() => []), findHome()]);
  return list
    .filter(({ name }) => ENDINGS.test(name))
    .map((item) => ({ ...item, path: item.path ?? `${place}/${item.name}` }))
    .sort((a, b) => b.modified - a.modified);
}

/** A scanned page as large as the paper was. PDF counts 72 points to the inch. */
export function sheetFor(width, height, dpi) {
  const size = [width, height].map((dots) => (dots * 72) / (dpi || 300));
  return { page: size, size, at: [0, 0] };
}

/** Binds pages from the glass into one PDF beside them. `pages` are { path, dpi }. */
export async function bind(pages) {
  const sheets = [];
  for (const { path, dpi } of pages) {
    const bytes = bytesOf(await call('files.picture', path));
    const picture = await createImageBitmap(new Blob([bytes], { type: 'image/jpeg' }));
    const { width, height } = picture;
    picture.close();
    sheets.push({ bytes, width, height, sheet: sheetFor(width, height, dpi) });
  }
  const [{ path }] = pages;
  const file = await addPicture(path, baseOf(path), new Blob([pdfOf(sheets)]));
  // They are in the PDF now, and the Trash still has them.
  for (const page of pages) await call('files.trash', page.path).catch(() => {});
  return file;
}

/** Whether the bridge of this version knows nothing of scanners. */
export const isUnknown = ({ message }) => /^Unknown request/.test(message);
