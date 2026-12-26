/**
 * How a text looks: { family, weight, italic, size, color, underline, strike, spacing, ligatures,
 * features }. Only what differs from the letters of the app is in it.
 */
import { cssName } from './fonts.js';

/** What a font may be able to do, by the names in OpenType. The rest is needed to write at all. */
const FEATURES = {
  tnum: 'Numbers of one width',
  pnum: 'Numbers of their own width',
  onum: 'Old style numbers',
  lnum: 'Tall numbers',
  zero: 'Zero with a stroke',
  frac: 'Fractions',
  ordn: 'Small letters after numbers',
  sups: 'Raised',
  subs: 'Lowered',
  smcp: 'Small capitals',
  c2sc: 'Capitals as small capitals',
  case: 'Symbols that match capitals',
  titl: 'Letters for titles',
  swsh: 'Swashes',
  salt: 'Other letter forms',
  hist: 'Historical letters',
  dlig: 'More ligatures',
  hlig: 'Historical ligatures',
};

export function featureName(tag) {
  const [, kind, number] = /^(ss|cv)(\d\d)$/.exec(tag) ?? [];
  if (Number(number) > 0) return `${kind === 'ss' ? 'Style set' : 'Letter form'} ${Number(number)}`;
  return Object.hasOwn(FEATURES, tag) ? FEATURES[tag] : null;
}

/** The ones somebody can choose, in the order of the list above. */
export const chosenFrom = (tags) => {
  const order = Object.keys(FEATURES);
  const place = (tag) => (order.includes(tag) ? order.indexOf(tag) : order.length);
  return tags.filter(featureName).sort((a, b) => place(a) - place(b) || a.localeCompare(b));
};

const inside = (value, from, to) => typeof value === 'number' && value >= from && value <= to;

/** Takes only what can be right, because it may come from an older state or another computer. */
export function readLook(value) {
  const look = {};
  if (!value || typeof value !== 'object') return look;
  const { family, weight, size, color, spacing, features } = value;
  if (typeof family === 'string' && family && family.length <= 200) look.family = family;
  if (inside(weight, 100, 900)) look.weight = weight;
  if (inside(size, 8, 96)) look.size = size;
  if (/^#[0-9a-f]{6}$/i.test(color)) look.color = color;
  if (inside(spacing, -5, 20) && spacing) look.spacing = spacing;
  for (const name of ['italic', 'underline', 'strike']) if (value[name] === true) look[name] = true;
  if (value.ligatures === false) look.ligatures = false;
  if (Array.isArray(features)) {
    const known = [...new Set(features)].filter(
      (tag) => typeof tag === 'string' && featureName(tag),
    );
    if (known.length) look.features = known;
  }
  return look;
}

export const isPlain = (look) => !Object.keys(readLook(look)).length;

/** For a canvas: its `font`, where `usual` are the letters without a choice. */
export function inkFont(value, size, usual, usualWeight = 400) {
  const { family, weight = usualWeight, italic } = readLook(value);
  return `${italic ? 'italic ' : ''}${weight} ${size}px ${family ? `${cssName(family)}, ` : ''}${usual}`;
}

/** The room between the letters, for a canvas and for a style. */
export const spaceOf = (value, size) => `${((readLook(value).spacing ?? 0) / 100) * size}px`;

/** For a style attribute. The size belongs to the app, because its headings follow it. */
export function lookStyle(value) {
  const { family, weight, italic, color, underline, strike, spacing, ligatures, features } =
    readLook(value);
  const lines = [underline && 'underline', strike && 'line-through'].filter(Boolean).join(' ');
  return Object.entries({
    // Emoji and letters that the font does not have come from the fonts of the system.
    'font-family': family && `${cssName(family)},var(--font)`,
    'font-weight': weight,
    'font-style': italic && 'italic',
    color,
    'text-decoration': lines,
    'letter-spacing': spacing && `${spacing / 100}em`,
    'font-variant-ligatures': ligatures === false && 'none',
    'font-feature-settings': features?.map((tag) => `"${tag}"`).join(','),
  })
    .filter(([, now]) => now)
    .map(([name, now]) => `${name}:${now}`)
    .join(';');
}
