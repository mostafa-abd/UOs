/** Wallpapers that change by themselves: one of ours, or a picture from a folder of the user. */
import { registerActions } from '../core/actions.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call } from '../core/system.js';
import { wallpapers } from '../art/wallpapers.js';
import { isDue, nextOf } from '../data/look.js';
import { useAsWallpaper } from './appearance.js';
import { notify } from './notifications.js';

const MINUTE = 60_000;
let timer = null;
let shown = '';
/** True while the next one is on its way, so that it does not count as a choice of the user. */
let changing = false;
/** An own picture is set again at every start, when it is ready. That is no choice either. */
let chosen = prefs.wallpaper;

async function nextWallpaper() {
  if (changing) return;
  changing = true;
  try {
    const from = prefs.wallpaperFrom;
    if (from === 'all') {
      setPref('wallpaper', nextOf(Object.keys(wallpapers), prefs.wallpaper) ?? prefs.wallpaper);
    } else {
      const pictures = (await call('files.collect', from, 'picture')).map(({ path }) => path);
      if (!pictures.length) throw new Error(`There are no pictures in ${from}`);
      shown = nextOf(pictures, shown) ?? pictures[0];
      await useAsWallpaper(shown);
    }
  } finally {
    changing = false;
    setPref('wallpaperLast', Date.now());
  }
}

function look() {
  // Nobody sees it, and the lock of an installed system has a copy of its own.
  if (document.hidden || !isDue(prefs.wallpaperEvery, prefs.wallpaperLast)) return;
  nextWallpaper().catch(({ message }) => {
    // It would say the same every few minutes.
    setPref('wallpaperEvery', '0');
    notify('settings', 'The wallpaper does not change any more', message);
  });
}

function start() {
  clearInterval(timer);
  timer = Number(prefs.wallpaperEvery) ? setInterval(look, MINUTE) : null;
}

export function initWallpaperTime() {
  registerActions({
    'wallpaper:next': () =>
      nextWallpaper().catch(({ message }) => notify('settings', 'Wallpaper', message)),
  });
  onPrefChange((key) => {
    if (key === 'wallpaperEvery' || key === 'wallpaperFrom') {
      start();
      if (Number(prefs.wallpaperEvery) && key === 'wallpaperFrom') setPref('wallpaperLast', 0);
      look();
    }
    // One that was chosen by hand stays as long as the others.
    if (key !== 'wallpaper' || prefs.wallpaper === chosen) return;
    chosen = prefs.wallpaper;
    if (!changing) setPref('wallpaperLast', Date.now());
  });
  start();
  if (timer) setTimeout(look, 5000);
}
