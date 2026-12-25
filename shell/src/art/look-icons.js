/** Draws the icons that people make for their things. data/looks.js says what a look is. */
import { colorTile, folderColor, raised, safe, thing } from './icons.js';
import { mix } from './light.js';
import * as things from './things.js';

const PAPER = '#6b6f78';
const TILE = '#5b6472';

const FONTS = 'Noto Color Emoji, Apple Color Emoji, Segoe UI Emoji, sans-serif';
const written = (emoji, x, y, size) =>
  `<text x="${x}" y="${y}" text-anchor="middle" font-family="${FONTS}" font-size="${size}">${emoji}</text>`;
const lines = (path, x, y, scale, stroke, width = 1.9) =>
  `<g transform="translate(${x} ${y}) scale(${scale})" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"><path d="${path}"/></g>`;
/** A sign that is pressed into its ground, as on a folder. */
const pressed = (path, x, y, scale, color) =>
  lines(path, x, y + 0.8, scale, '#ffffff8c') + lines(path, x, y, scale, color);

/* ---------- Pictures ---------- */

/** Pictures that are not there, such as those of a disk that comes from another computer. */
const missing = new Set();
const firsts = new Map();
export const pictureIsBack = (name) => missing.delete(name);

function pictureIcon(name, url, first) {
  if (!url || missing.has(name)) return first();
  firsts.set(name, first);
  return `<img class="icon look-picture" data-look="${safe(name)}" src="${safe(url)}" alt="" draggable="false">`;
}

globalThis.document?.addEventListener?.(
  'error',
  ({ target }) => {
    const name = target.dataset?.look;
    if (!name || !target.matches('.look-picture')) return;
    missing.add(name);
    target.outerHTML = firsts.get(name)?.() ?? '';
  },
  true,
);

/* ---------- Things ---------- */

/**
 * `mark` is the path of the symbol, and `first` draws what is there without a look. `own` is the
 * symbol that the folder has from the start.
 */
export function folderLook({ color, mark, emoji, picture, url }, first, own) {
  if (picture) return pictureIcon(picture, url, first);
  const ground = color ?? folderColor();
  const sign = emoji ? '' : (mark ?? own);
  return thing(
    `look-folder-${ground}-${sign}-${emoji}`,
    () => things.folder(ground, sign) + (emoji ? written(emoji, 32, 47.5, 23) : ''),
  );
}

export function fileLook({ color, mark, emoji, picture, url }, first, label = '') {
  if (picture) return pictureIcon(picture, url, first);
  const paper = color && [mix(color, '#ffffff', 0.78), mix(color, '#ffffff', 0.52)];
  const ink = color ? mix(color, '#000000', 0.25) : PAPER;
  const sign = emoji ? written(emoji, 32, 53, 22) : mark ? pressed(mark, 20, 31.5, 1, ink) : '';
  return thing(
    `look-file-${color}-${mark}-${emoji}-${sign ? '' : label}`,
    () => things.file(sign ? '' : String(label), color ?? PAPER, paper) + sign,
  );
}

export function diskLookIcon({ color, mark, emoji, picture, url }, first, kind) {
  if (picture) return pictureIcon(picture, url, first);
  const shape = kind === 'disc' ? 'outside' : kind;
  const ink = color ? mix(color, '#000000', 0.45) : '#5a6274';
  const sign = emoji ? written(emoji, 32, 32, 18) : mark ? pressed(mark, 23, 14.5, 0.75, ink) : '';
  return thing(
    `look-disk-${color}-${mark}-${emoji}-${kind}`,
    () => things.disk(shape, color) + sign,
  );
}

/**
 * `first` draws the app in another color, or as it comes without one. A color that somebody chose
 * stays whatever style the icons have.
 */
export function appLook({ color, mark, emoji, picture, url }, first) {
  if (picture) return pictureIcon(picture, url, first);
  if (!mark && !emoji) return first(color);
  const art = emoji
    ? () => written(emoji, 32, 44, 34)
    : raised(lines(mark, 16.5, 16.5, 1.29, '#fff', 1.8));
  return colorTile(`look-${mark}-${emoji}`, color ?? TILE, art, Boolean(color));
}
