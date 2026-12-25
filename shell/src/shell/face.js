/** The picture of the user: letters, a sign, or a small copy of a photo. */
import { esc } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, installed } from '../core/system.js';
import { avatar } from '../art/icons.js';
import { hueOfPerson, initialsOf, knownAccount } from './account.js';

/** For the page, and for the locked screen, which has a program of its own. */
const LARGE = 192;
const SMALL = 96;
const SIGN = 'sign:';

export const signs = [
  ...['🦊', '🐼', '🐱', '🐶', '🦁', '🐸', '🦉', '🐙'],
  ...['🌻', '🌵', '🍉', '🍋', '⚽', '🎸', '🚀', '⭐'],
];

/** `letters` stand there when nothing was chosen. */
export function face(letters, hue) {
  const { userFace } = prefs;
  if (userFace.startsWith('data:'))
    return avatar(`<img src="${esc(userFace)}" alt="" draggable="false">`, hue);
  return userFace.startsWith(SIGN)
    ? avatar(`<span class="sign">${esc(userFace.slice(SIGN.length))}</span>`, hue)
    : avatar(esc(letters), hue);
}

/** Draws into a square. A photo is cut at its longer sides. */
function canvasOf(side, paint) {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [side, side];
  paint(canvas.getContext('2d', { willReadFrequently: true }), side);
  return canvas;
}

const photo = (picture) => (context, side) => {
  const { naturalWidth: width, naturalHeight: height } = picture;
  const cut = Math.min(width, height);
  // The head is more often in the upper half.
  const top = (height - cut) * 0.35;
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, (width - cut) / 2, top, cut, cut, 0, 0, side, side);
};

const sign = (text, hue) => (context, side) => {
  const color = context.createLinearGradient(0, 0, 0, side);
  color.addColorStop(0, `hsl(${hue} 42% 62%)`);
  color.addColorStop(1, `hsl(${hue} 42% 42%)`);
  context.fillStyle = color;
  context.fillRect(0, 0, side, side);
  context.font = `${side * 0.58}px "Noto Color Emoji", sans-serif`;
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  context.fillText(text, side / 2, side * 0.54);
};

async function load(address) {
  const picture = new Image();
  picture.src = address;
  await picture.decode().catch(() => {
    throw new Error('This picture cannot be opened');
  });
  return picture;
}

/** The locked screen reads the width and the height, then red, green and blue of every point. */
export function pointsOf(data, side) {
  const bytes = [side, 0, side, 0];
  for (let at = 0; at < data.length; at += 4) bytes.push(data[at], data[at + 1], data[at + 2]);
  let letters = '';
  for (const byte of bytes) letters += String.fromCharCode(byte);
  return btoa(letters);
}

async function tellLock() {
  if (!installed) return;
  const { userFace } = prefs;
  if (!userFace) return call('people.face', '');
  const paint = userFace.startsWith(SIGN)
    ? sign(userFace.slice(SIGN.length), hueOfPerson(knownAccount()?.uid))
    : photo(await load(userFace));
  const { data } = canvasOf(SMALL, paint).getContext('2d').getImageData(0, 0, SMALL, SMALL);
  return call('people.face', pointsOf(data, SMALL));
}

export function useSign(text) {
  setPref('userFace', text && SIGN + text);
  return tellLock();
}

/** A copy of a photo from the home folder, so the file itself can be moved or deleted. */
export async function usePhoto(path) {
  const picture = await load(`data:image/*;base64,${await call('files.picture', path)}`);
  setPref('userFace', canvasOf(LARGE, photo(picture)).toDataURL('image/webp', 0.85));
  return tellLock();
}

export const ownFace = () => {
  const { name = 'This computer', uid } = knownAccount() ?? {};
  return face(initialsOf(name), hueOfPerson(uid));
};
