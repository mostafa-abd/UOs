/**
 * Draws ../icon.svg, the icon of our code editor, with the light that all icons of the system share.
 *
 *   node apps/code/build/icon.mjs
 */
/* global URL */
import { writeFileSync } from 'node:fs';
import { edge, ground, soften, stop } from '../../../shell/src/art/light.js';

const TILE = ['#3f4a78', '#141a38'];

/** A thick line with a shadow, a side and light from above. */
function bar(path, width, [light, dark, side]) {
  const id = `@f${bar.count++}`;
  const line = (color, down = 0, wide = width, more = '') =>
    `<path d="${path}" transform="translate(0 ${down})" fill="none" stroke="${color}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round"${more}/>`;
  return (
    `<defs><linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="18" x2="0" y2="46">${stop(light)}${stop(dark, 1)}</linearGradient></defs>` +
    soften(line('#01040f', 3, width, ' stroke-opacity=".5"'), 1.4) +
    line(side, 1.4) +
    line(`url(#${id})`) +
    line('#fff', -width * 0.24, width * 0.2, ' stroke-opacity=".45"')
  );
}
bar.count = 0;

const drawing =
  ground(...TILE, { lit: 0.34 }) +
  bar('M20.500 21.500 11.500 32l9 10.500', 5, ['#8ff0ff', '#1f9df5', '#0b57ad']) +
  bar('M43.500 21.500 52.500 32l-9 10.500', 5, ['#8ff0ff', '#1f9df5', '#0b57ad']) +
  bar('M26.500 23.500v9.500a5.500 5.500 0 0 0 11 0v-9.500', 5.2, [
    '#ffe08a',
    '#ff9d2e',
    '#b85a08',
  ]) +
  edge();

writeFileSync(
  new URL('../icon.svg', import.meta.url),
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="512" height="512">${drawing.replaceAll('@', 'i')}</svg>\n`,
);
