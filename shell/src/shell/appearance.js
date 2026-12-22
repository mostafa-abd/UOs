import { $ } from '../core/dom.js';
import { isDark, prefs } from '../core/prefs.js';
import { folderColors } from '../art/icons.js';
import { getWallpaper } from '../art/wallpapers.js';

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

let painted = '';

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
}

export function applyLiveSettings() {
  document.documentElement.style.setProperty('--glass-amount', `${8 + prefs.glass * 0.7}%`);
  $('#dimmer').style.opacity = ((100 - prefs.brightness) / 100) * 0.7;
}

export function applyAppearance() {
  const root = document.documentElement;
  root.style.colorScheme = prefs.theme === 'auto' ? '' : prefs.theme;
  root.style.setProperty('--accent', accents[prefs.accent][1]);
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
