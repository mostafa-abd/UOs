import { $ } from '../core/dom.js';
import { colorFrom, sidebarCover, tintAmount } from '../core/color.js';
import { isDark, prefs, setPref } from '../core/prefs.js';
import { call, installed, status } from '../core/system.js';
import { folderColors } from '../art/icons.js';
import { getWallpaper, loadOwnWallpaper, setOwnWallpaper } from '../art/wallpapers.js';
import { canChangePicture } from './picture.js';

export const accents = {
  blue: ['Blue', '#0a7aff'],
  purple: ['Purple', '#953d96'],
  pink: ['Pink', '#f74f9e'],
  red: ['Red', '#e0383e'],
  orange: ['Orange', '#f7821b'],
  yellow: ['Yellow', '#ffc726'],
  green: ['Green', '#62ba46'],
  graphite: ['Graphite', '#8c8c91'],
};

/** The chosen theme color, ready for CSS. */
export const accentColor = () =>
  accents[prefs.accent]?.[1] ?? colorFrom(prefs.accentHue, prefs.accentShade);

let painted = '';
let thumb = '';

/** The wallpaper in the size of a desktop thumbnail, as a CSS image. */
export const wallpaperThumb = () => thumb;

/**
 * A small blurred copy of the wallpaper. Sidebars show the piece that lies behind them, which
 * looks like frosted glass and costs nothing, while a live blur is redrawn with every frame.
 */
function frostWallpaper() {
  const canvas = document.createElement('canvas');
  canvas.width = 160;
  canvas.height = 90;
  const context = canvas.getContext('2d');
  context.filter = 'blur(6px) saturate(1.9)';
  // Larger than the canvas, so the blur does not fade out at the edges.
  context.drawImage($('#wallpaper'), -14, -8, 188, 106);
  const root = document.documentElement;
  root.style.setProperty('--frost', `url(${canvas.toDataURL('image/jpeg', 0.9)})`);
}

/**
 * The locked screen of an installed system is drawn by a program of its own, which cannot see
 * this page. It gets a small blurred copy: the width and the height in 16 bits each, then red,
 * green and blue of every point.
 */
function sendLockPicture() {
  if (!installed) return;
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [240, 135];
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.filter = 'blur(3px)';
  context.drawImage($('#wallpaper'), -11, -6, 262, 147);
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
  const bytes = [canvas.width, 0, canvas.height, 0, ...data.filter((_, at) => at % 4 < 3)];
  const letters = bytes.map((byte) => String.fromCharCode(byte)).join('');
  call('session.wallpaper', btoa(letters)).catch(() => {});
}

function drawThumb() {
  const canvas = document.createElement('canvas');
  canvas.width = 296;
  canvas.height = Math.round((296 * innerHeight) / innerWidth);
  canvas.getContext('2d').drawImage($('#wallpaper'), 0, 0, canvas.width, canvas.height);
  thumb = `url(${canvas.toDataURL('image/jpeg', 0.9)})`;
}

/** The wallpaper is drawn once per choice and theme, then stays a plain bitmap. */
export function paintWallpaper() {
  const dark = isDark();
  const key = `${prefs.wallpaper}-${dark}`;
  if (key === painted) return;
  painted = key;
  const ratio = Math.max(1, innerWidth / innerHeight, innerHeight / innerWidth / 1.6);
  const width = Math.min(
    1920,
    Math.round(Math.max(innerWidth, 960) * Math.min(devicePixelRatio, 1.5)),
  );
  getWallpaper(prefs.wallpaper).draw(
    $('#wallpaper'),
    width,
    Math.round(width / Math.min(ratio, 1.78)),
    dark,
  );
  frostWallpaper();
  drawThumb();
  sendLockPicture();
}

/** Also when it is the wallpaper already, because every small preview has to change with it. */
function showOwnWallpaper() {
  painted = '';
  setPref('wallpaper', 'own');
}

/** Shows the picture of the user, if it was the wallpaper the last time. */
export const startOwnWallpaper = () =>
  loadOwnWallpaper()
    .then((found) => {
      if (prefs.wallpaper !== 'own') return;
      if (found) showOwnWallpaper();
      else setPref('wallpaper', 'dunes');
    })
    // The choice stays, because the picture may be there at the next start.
    .catch(() => prefs.wallpaper === 'own' && showOwnWallpaper());

/** Makes a picture from the home folder the wallpaper. The page cannot read files itself. */
export async function useAsWallpaper(path) {
  await setOwnWallpaper(`data:image/*;base64,${await call('files.picture', path)}`).catch(
    (error) => {
      // A picture that the browser cannot open has no reason of its own.
      throw error instanceof DOMException ? new Error('This picture cannot be opened') : error;
    },
  );
  showOwnWallpaper();
}

export function applyLiveSettings() {
  const { style } = document.documentElement;
  style.setProperty('--accent', accentColor());
  style.setProperty('--glass-amount', `${8 + prefs.glass * 0.7}%`);
  style.setProperty('--sidebar-amount', `${sidebarCover(prefs.sidebarGlass)}%`);
  style.setProperty('--tint', `${tintAmount(prefs.windowTint)}%`);
  $('#dimmer').style.opacity = Math.max(0, (100 - prefs.brightness) / 100) * 0.7;
  // A display that can change its own light needs no layer that darkens the picture.
  $('#dimmer').hidden =
    status()?.brightness != null || canChangePicture() || prefs.brightness >= 100;
}

export function applyAppearance() {
  const root = document.documentElement;
  root.style.colorScheme = prefs.theme === 'auto' ? '' : prefs.theme;
  root.style.setProperty(
    '--highlight',
    prefs.highlight === 'auto'
      ? 'color-mix(in srgb, var(--accent), transparent 65%)'
      : `${folderColors[prefs.highlight]}99`,
  );
  document.body.classList.toggle('reduce-glass', prefs.reduceGlass);
  document.body.classList.toggle('reduce-motion', prefs.reduceMotion);
  applyLiveSettings();
  paintWallpaper();
}

export function watchSystemTheme(onChange) {
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', onChange);
  new MutationObserver(onChange).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['data-theme'],
  });
}
