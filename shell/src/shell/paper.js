/**
 * Drawings for what is shown above the windows of real apps. The page cannot be there itself, so
 * it draws the words and the icons, and a small program of the system shows them on glass
 * (system/, universal-os-overlay). See cards.js.
 */
import { isRightToLeft } from '../core/lines.js';
import { call, system } from '../core/system.js';
import { iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { imageIcon } from '../art/icons.js';
import { symbols } from '../art/symbols.js';

let font = '';
/** The font of the page. A canvas does not wait until it is loaded. */
export async function loadFont() {
  font ||= getComputedStyle(document.body).fontFamily;
  await Promise.all(
    [400, 600].map((weight) => document.fonts.load(`${weight} 13px ${font}`)),
  ).catch(() => {});
}

/** A canvas as sharp as the display. The sides are in points. */
export function makePaper(width, height) {
  const canvas = document.createElement('canvas');
  const scale = devicePixelRatio;
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const ink = canvas.getContext('2d', { willReadFrequently: true });
  ink.scale(canvas.width / width, canvas.height / height);
  return { canvas, ink, width, height };
}

let ruler;
export const fontOf = (size, weight = 400) => `${weight} ${size}px ${font}`;
export function measureWith(size, weight) {
  const now = fontOf(size, weight);
  ruler ??= document.createElement('canvas').getContext('2d');
  return (text) => {
    ruler.font = now;
    return ruler.measureText(text).width;
  };
}

/** Writes one line. Arabic and Hebrew begin at the right end of the room. */
export function write(ink, text, [x, y, width], { size, weight, color, align = 'start' }) {
  const isTurned = isRightToLeft(text);
  ink.font = fontOf(size, weight);
  ink.fillStyle = color;
  ink.textBaseline = 'middle';
  ink.direction = isTurned ? 'rtl' : 'ltr';
  ink.textAlign = align;
  const places = {
    start: isTurned ? x + width : x,
    center: x + width / 2,
    end: isTurned ? x : x + width,
  };
  ink.fillText(text, places[align], y);
}

export function box(ink, [x, y, width, height], radius, color) {
  ink.beginPath();
  ink.roundRect(x, y, width, height, radius);
  ink.fillStyle = color;
  ink.fill();
}

/** One of the line symbols of the shell. */
export function drawSymbol(ink, name, x, y, size, color, weight = 1.8) {
  ink.save();
  ink.translate(x, y);
  ink.scale(size / 24, size / 24);
  ink.strokeStyle = color;
  ink.lineWidth = weight;
  ink.lineCap = ink.lineJoin = 'round';
  ink.stroke(new Path2D(symbols[name]));
  ink.restore();
}

/* ---------- Icons ---------- */

/** Addresses of icons with what is in them. A picture from another place cannot be passed on. */
const known = new Map();

async function readIcon(address) {
  if (address.startsWith('data:') || !system) return address;
  if (!known.has(address)) {
    if (known.size > 30) known.clear();
    const path = address.startsWith('file://') && decodeURIComponent(address.slice(7));
    known.set(address, path ? await call('notices.icon', path).catch(() => null) : null);
  }
  return known.get(address);
}

/** Most icons are pictures already. The others are drawings, which need a size of their own. */
export function addressOfIcon(icon, side) {
  const [, picture] = /^<img [^>]*\bsrc="([^"]+)"/.exec(icon) ?? [];
  if (picture) return picture;
  const drawing = icon
    .replace('<svg ', `<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}" `)
    // A picture on its own does not know the colors of the page.
    .replaceAll(
      'var(--accent)',
      getComputedStyle(document.documentElement).getPropertyValue('--accent') || '#0a7aff',
    );
  return `data:image/svg+xml,${encodeURIComponent(drawing)}`;
}

/** Loads the icon of an app, or the picture that came with a message. */
export async function loadIcon(id, picture, size) {
  const app = findApp(id);
  const address = picture ?? (app?.image && (await readIcon(app.image)));
  const own = app?.image ? iconFor(null) : iconFor(id);
  const icon = address ? imageIcon(address, true) : own;
  const image = new Image();
  image.src = addressOfIcon(icon, size * devicePixelRatio);
  await image.decode();
  return image;
}

/** Dots that came with a message: red, green, blue and how much is seen. */
export function readDots({ width, height, data }) {
  const bytes = Uint8ClampedArray.from(atob(data), (letter) => letter.charCodeAt(0));
  const canvas = document.createElement('canvas');
  Object.assign(canvas, { width, height });
  canvas.getContext('2d').putImageData(new ImageData(bytes, width, height), 0, 0);
  return canvas;
}

/** The dots of a drawing as text for the bridge. */
export function dotsOf(canvas) {
  const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
  let text = '';
  for (let at = 0; at < data.length; at += 0x8000)
    text += String.fromCharCode(...data.subarray(at, at + 0x8000));
  return btoa(text);
}
