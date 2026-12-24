/**
 * The light that all icons share. It comes from above, a little from the left. Things stand on a
 * tile, are a few points thick and throw a small shadow. That is too much work to draw again and
 * again on a computer without graphics, so bake.js turns each drawing into plain points once.
 */

/** A square with corners that ease into the sides instead of starting at once. */
export const SQUIRCLE =
  'M21 4H43C50.500 4 54 5.400 56.300 7.700S60 13.500 60 21V43C60 50.500 58.600 54 56.300 56.300S50.500 60 43 60H21C13.500 60 10 58.600 7.700 56.300S4 50.500 4 43V21C4 13.500 5.400 10 7.700 7.700S13.500 4 21 4Z';

/* ---------- Colors ---------- */

const clamp = (value) => Math.min(255, Math.max(0, Math.round(value)));
const hex = (parts) =>
  `#${parts.map((part) => clamp(part).toString(16).padStart(2, '0')).join('')}`;

/** The chosen theme color can be a color of OKLCH, see core/color.js. */
function fromOklch(lightness, chroma, hue) {
  const a = chroma * Math.cos((hue * Math.PI) / 180);
  const b = chroma * Math.sin((hue * Math.PI) / 180);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const light = (value) =>
    255 * (value <= 0.0031308 ? 12.92 * value : 1.055 * value ** (1 / 2.4) - 0.055);
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map((value) => light(Math.max(0, value)));
}

/** Red, green and blue of the first color in a text, such as "#0a7aff" or "oklch(0.6 0.17 255)". */
export function parts(color) {
  const oklch = /oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)/.exec(color);
  if (oklch) return fromOklch(...oklch.slice(1).map(Number));
  const digits = /#([0-9a-f]{6}|[0-9a-f]{3})/i.exec(color)?.[1] ?? '5b6472';
  const six = digits.length === 3 ? digits.replace(/./g, '$&$&') : digits;
  return [0, 2, 4].map((at) => parseInt(six.slice(at, at + 2), 16));
}

/** `much` of 1 is all of the second color. */
export function mix(color, other, much) {
  const [from, to] = [parts(color), parts(other)];
  return hex(from.map((value, i) => value + (to[i] - value) * much));
}

/** How light a color is to the eye, from 0 to 1. */
export const lightness = (color) => {
  const [red, green, blue] = parts(color);
  return (red * 0.299 + green * 0.587 + blue * 0.114) / 255;
};

/* ---------- Shapes. "@" becomes the number of the picture, so names never meet. ---------- */

let count = 0;
/** Names inside one picture. */
const name = () => `@n${count++}`;

export const stop = (color, at = 0, opacity = 1) =>
  `<stop offset="${at}" stop-color="${color}"${opacity === 1 ? '' : ` stop-opacity="${opacity}"`}/>`;

/** A gradient from the top to the bottom of a shape. Returns the definition and its use. */
export function fade(top, bottom, { along = 'x2="0" y2="1"' } = {}) {
  const id = name();
  return [
    `<linearGradient id="${id}" ${along}>${stop(top)}${stop(bottom, 1)}</linearGradient>`,
    `url(#${id})`,
  ];
}

/** Light on something round. */
export function ball(light, color, dark, { at = '.36 .27', size = 0.8 } = {}) {
  const id = name();
  const [x, y] = at.split(' ');
  return [
    `<radialGradient id="${id}" cx="${x}" cy="${y}" r="${size}">${stop(light)}${stop(color, 0.5)}${stop(dark, 1)}</radialGradient>`,
    `url(#${id})`,
  ];
}

/** Makes a drawing soft, for shadows and for light. */
export function soften(drawing, soft) {
  const blur = name();
  return `<filter id="${blur}" filterUnits="userSpaceOnUse" x="0" y="0" width="64" height="64" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="${soft}"/></filter><g filter="url(#${blur})">${drawing}</g>`;
}

/** The soft shadow of a shape that was named before. */
export function shadow(id, { down = 1.6, soft = 1.3, strong = 0.32, color = '#04102a' } = {}) {
  const blur = name();
  return `<filter id="${blur}" x="-.4" y="-.4" width="1.8" height="1.8" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="${soft}"/></filter><use href="#${id}" y="${down}" fill="${color}" fill-opacity="${strong}" filter="url(#${blur})"/>`;
}

/**
 * Something with volume: its shadow, its side, its face, and the light on its upper edge.
 * `face` is a color, two colors or a fill that exists. `side` is the color of the edge below.
 */
export function solid(
  path,
  { face, side, thick = 1.1, rim = 0.9, down, soft, strong, color, more = '', rule = '' } = {},
) {
  const id = name();
  const [define, fill] = Array.isArray(face) ? fade(...face) : ['', face];
  const even = rule && ` fill-rule="${rule}"`;
  const cast = strong === 0 ? '' : shadow(id, { down: (down ?? 1.3) + thick, soft, strong, color });
  return (
    `<defs><path id="${id}" d="${path}"${even}/>${define}</defs>${cast}` +
    (thick ? `<use href="#${id}" y="${thick}" fill="${side}"/>` : '') +
    `<use href="#${id}" fill="${fill}"/>${more}` +
    (rim
      ? `<use href="#${id}" fill="none" stroke="url(#@r)" stroke-width=".6" opacity="${rim}"/>`
      : '')
  );
}

export const rounded = (x, y, width, height, radius) => {
  const r = Math.min(radius, width / 2, height / 2);
  return `M${x + r} ${y}h${width - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${height - 2 * r}a${r} ${r} 0 0 1-${r} ${r}h-${width - 2 * r}a${r} ${r} 0 0 1-${r}-${r}v-${height - 2 * r}a${r} ${r} 0 0 1 ${r}-${r}z`;
};
export const circle = (x, y, r) =>
  `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0-${2 * r} 0z`;

/** A groove that is pressed into its ground: dark at the top, with light below it. */
export const groove = (path, width, { line, gloss }) =>
  `<path d="${path}" fill="none" stroke="#fff" stroke-opacity="${gloss}" stroke-width="${width}" stroke-linecap="round" transform="translate(0 .7)"/><path d="${path}" fill="none" stroke="${line}" stroke-width="${width}" stroke-linecap="round"/>`;

/* ---------- The tile ---------- */

/** What lies under everything on a tile. */
export const ground = (top, bottom, { lit = 0.42, cast = 0.34 } = {}) =>
  `<defs><path id="@t" d="${SQUIRCLE}"/><clipPath id="@c"><use href="#@t"/></clipPath>` +
  `<linearGradient id="@b" x2="0" y2="1">${stop(top)}${stop(bottom, 1)}</linearGradient>` +
  // The light on the upper edge of things, and a trace of it that comes back from below.
  `<linearGradient id="@r" x2="0" y2="1">${stop('#fff')}${stop('#fff', 0.4, 0.25)}${stop('#fff', 0.8, 0)}${stop('#fff', 1, 0.3)}</linearGradient>` +
  `<radialGradient id="@h" cx=".5" cy="-.12" r=".85">${stop('#fff', 0, lit)}${stop('#fff', 0.55, 0.1)}${stop('#fff', 1, 0)}</radialGradient>` +
  `<linearGradient id="@d" x2="0" y2="1">${stop('#000820', 0.55, 0)}${stop('#000820', 1, lightness(bottom) > 0.78 ? 0.05 : 0.16)}</linearGradient></defs>` +
  (cast ? shadow('@t', { down: 1.3, soft: 1.1, strong: cast, color: '#000' }) : '') +
  '<use href="#@t" fill="url(#@b)"/><use href="#@t" fill="url(#@h)"/><use href="#@t" fill="url(#@d)"/>';

/** The edge of the tile, over everything: light from the top left, and a dark line around it. */
export const edge = () =>
  `<defs><linearGradient id="@e" x2=".75" y2="1">${stop('#fff', 0, 0.95)}${stop('#fff', 0.28, 0.42)}${stop('#fff', 0.62, 0.1)}${stop('#fff', 1, 0.5)}</linearGradient></defs>` +
  '<g clip-path="url(#@c)">' +
  soften(
    '<use href="#@t" fill="none" stroke="#fff" stroke-opacity=".34" stroke-width="2.600"/>',
    0.9,
  ) +
  '<use href="#@t" fill="none" stroke="url(#@e)" stroke-width="1.500"/></g>' +
  '<use href="#@t" fill="none" stroke="#000" stroke-opacity=".12" stroke-width=".4"/>';

/** Puts a drawing together, as an address that an image can have. */
export function picture(inside) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${inside.replaceAll('@', 'i')}</svg>`;
  // Only what an address cannot hold. All else stays readable, and short.
  const text = svg.replace(/["#%<>]/g, (letter) =>
    letter === '"' ? "'" : `%${letter.charCodeAt(0).toString(16)}`,
  );
  return `data:image/svg+xml,${text}`;
}

/** Names start again with each picture, so the same picture is the same text. */
export const restart = () => (count = 0);
