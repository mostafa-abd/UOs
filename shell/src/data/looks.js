/**
 * The icon that the user gave to a file, a folder, a disk or an app: { color, symbol, emoji,
 * picture }, or null for its first one. It is kept as a short text, such as
 * "color=#ff9a0a;symbol=star". system/src/looks.rs knows the same rules.
 */
import { call, system } from '../core/system.js';
import { lookSymbols } from '../art/look-symbols.js';
import { symbols } from '../art/symbols.js';
import { pictureIsBack } from '../art/look-icons.js';
import { fileUrl } from './home-files.js';

const FOLDER = '.local/share/universal-os/looks';
const rules = {
  color: /^#[0-9a-f]{6}$/i,
  symbol: /^[a-z0-9]{1,24}$/i,
  emoji: /^[^\p{Cc}\s<>&"'=;\\]{1,24}$/u,
  picture: /^(?:[0-9a-f]{32}\.(?:webp|png)|sample-\d+)$/,
};

export const symbolPath = (name) =>
  Object.hasOwn(lookSymbols, name)
    ? lookSymbols[name]
    : Object.hasOwn(symbols, name)
      ? symbols[name]
      : '';

/** Reads a look. What is not right in it is left out, wherever the text came from. */
export function readLook(text) {
  const look = {};
  for (const part of String(text ?? '').split(';')) {
    const at = part.indexOf('=');
    const [key, value] = [part.slice(0, at), part.slice(at + 1)];
    if (Object.hasOwn(rules, key) && rules[key].test(value)) look[key] = value;
  }
  if (look.symbol && !symbolPath(look.symbol)) delete look.symbol;
  return Object.keys(look).length ? look : null;
}

/** A picture is a look by itself, and a symbol and an emoji cannot both be on an icon. */
export function writeLook({ color, symbol, emoji, picture } = {}) {
  if (picture) return `picture=${picture}`;
  const mark = emoji ? `emoji=${emoji}` : symbol ? `symbol=${symbol}` : '';
  return [color && `color=${color}`, mark].filter(Boolean).join(';');
}

/** The first emoji in what somebody typed or pasted, or ''. */
export function firstEmoji(text) {
  const parts = globalThis.Intl?.Segmenter
    ? [...new Intl.Segmenter().segment(text)].map(({ segment }) => segment)
    : [...text];
  const isEmoji = (part) =>
    /\p{Extended_Pictographic}|\p{Regional_Indicator}|\u20e3/u.test(part) && rules.emoji.test(part);
  return parts.find(isEmoji) ?? '';
}

/** Only for the samples in a browser, which has no place for files. */
const samples = new Map();

/** Keeps a small picture, given as the address of its data, and returns its name. */
export async function keepPicture(address) {
  if (system) {
    const name = await call('looks.keep', address.slice(address.indexOf(',') + 1));
    pictureIsBack(name);
    return name;
  }
  const name = `sample-${samples.size + 1}`;
  samples.set(name, address);
  return name;
}

/** Where the page finds a picture. */
const pictureUrl = (name) => (system ? fileUrl(`${FOLDER}/${name}`) : (samples.get(name) ?? ''));

/** What look-icons.js needs to draw a look. */
export const drawable = (look) => ({
  ...look,
  mark: look.symbol && symbolPath(look.symbol),
  url: look.picture && pictureUrl(look.picture),
});
