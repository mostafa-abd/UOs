/**
 * The picture of the locked screen: the wallpaper, blurred, or one that was chosen only for it. The
 * locked screen of an installed system is drawn by a program of its own, which cannot see this page,
 * so it gets a copy.
 */
import { registerActions } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, installed } from '../core/system.js';
import { drawPicture, getWallpaper, pictureFrom, wallpapers } from '../art/wallpapers.js';
import { packPicture, sizeOnLock } from '../data/lock-picture.js';
import { notify } from './notifications.js';

/** A small copy for System Settings. It also says that there is a picture of the user. */
const SMALL = 'universal-os-lock-small';
/** What the program has. A large picture is not sent again with every start. */
const SENT = 'universal-os-lock-sent';
/** The longest side of the copy that is kept. */
const LONGEST = 1920;
let turn = 0;

export const ownLockPicture = () => localStorage.getItem(SMALL);

function canvasOf(width, height) {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [width, height];
  return canvas;
}

/** Small and blurred, so it costs next to nothing. */
function blurred() {
  const canvas = canvasOf(240, 135);
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.filter = 'blur(3px)';
  context.drawImage($('#wallpaper'), -11, -6, 262, 147);
  return canvas;
}

/** The picture that was chosen, or null when there is none any more. */
async function chosen() {
  const id = prefs.lockWallpaper;
  const canvas = canvasOf(1, 1);
  const size = sizeOnLock(innerWidth, innerHeight, devicePixelRatio);
  if (id === 'own') {
    const text = await call('saved.lockPicture');
    if (!text) return null;
    drawPicture(canvas, ...size, await pictureFrom(`data:image/jpeg;base64,${text}`));
  } else getWallpaper(id).draw(canvas, ...size, isDark());
  const [width, height] = size;
  // The time and the name have to be readable on bright pictures too.
  const context = canvas.getContext('2d');
  const shade = context.createLinearGradient(0, 0, 0, height);
  for (const [at, color] of [
    [0, '#0006'],
    [0.4, '#0000'],
    [0.65, '#0000'],
    [1, '#0007'],
  ])
    shade.addColorStop(at, color);
  context.shadowColor = 'transparent';
  context.fillStyle = shade;
  context.fillRect(0, 0, width, height);
  return canvas;
}

const send = (canvas) => {
  const { width, height } = canvas;
  const { data } = canvas.getContext('2d').getImageData(0, 0, width, height);
  return call('session.wallpaper', packPicture(width, height, data));
};

/** After the wallpaper, the choice, or day and night have changed. */
export async function updateLockPicture() {
  if (!installed) return;
  const mine = ++turn;
  const id = prefs.lockWallpaper;
  const name = id && id !== 'own' ? `${id}-${isDark()}` : id;
  if (name && localStorage.getItem(SENT) === name) return;
  try {
    const canvas = id ? await chosen() : blurred();
    if (mine !== turn) return;
    if (!canvas) return setPref('lockWallpaper', '');
    localStorage.removeItem(SENT);
    await send(canvas);
    if (mine === turn && name) localStorage.setItem(SENT, name);
  } catch {
    // The lock keeps the picture that it has, and the next start tries again.
  }
}

/** Without a password the page itself is the locked screen. */
export async function dressLock(element) {
  element.style.background = '';
  if (!prefs.lockWallpaper) return;
  const canvas = await chosen().catch(() => null);
  if (canvas)
    element.style.background = `center / cover url(${canvas.toDataURL('image/jpeg', 0.9)})`;
}

/** Keeps a copy, so the file itself can be moved or deleted. */
export async function useOnLock(path) {
  const picture = await pictureFrom(
    `data:image/*;base64,${await call('files.picture', path)}`,
  ).catch((error) => {
    // A picture that the browser cannot open has no reason of its own.
    throw error instanceof DOMException ? new Error('This picture cannot be opened') : error;
  });
  const { naturalWidth: width, naturalHeight: height } = picture;
  const copy = (longest, quality) => {
    const scale = Math.min(1, longest / Math.max(width, height));
    const canvas = canvasOf(1, 1);
    drawPicture(canvas, Math.ceil(width * scale), Math.ceil(height * scale), picture);
    return canvas.toDataURL('image/jpeg', quality);
  };
  await call('saved.keepLockPicture', copy(LONGEST, 0.88).split(',')[1]);
  localStorage.setItem(SMALL, copy(320, 0.86));
  localStorage.removeItem(SENT);
  if (prefs.lockWallpaper === 'own') updateLockPicture();
  else setPref('lockWallpaper', 'own');
}

/** For the list in System Settings: [id, name] of each. */
export const lockPictures = () => [
  ['', 'The wallpaper, blurred'],
  ...(ownLockPicture() || prefs.lockWallpaper === 'own' ? [['own', 'Your picture']] : []),
  ...Object.entries(wallpapers).map(([id, { name }]) => [id, name]),
];

export function initLockPicture(choose) {
  registerActions({
    'lock:picture': async () => {
      const path = await choose();
      if (path)
        useOnLock(path).catch(({ message }) =>
          notify('settings', 'The picture was not changed', message),
        );
    },
  });
  onPrefChange((key) => key === 'lockWallpaper' && updateLockPicture());
}
