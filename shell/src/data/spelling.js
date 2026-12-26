/**
 * The words of a text that can be spelled wrong, and which languages they can be from. The computer
 * knows what is right, see system/src/spelling.rs.
 */
import { baseOf } from './layouts.js';

/** Keyboard → languages. English of Britain counts beside the other one, see spelling.rs. */
const ofKeyboard = {
  ...{
    us: ['en'],
    gb: ['en', 'en-gb'],
    ie: ['en', 'en-gb'],
    au: ['en', 'en-gb'],
    nz: ['en', 'en-gb'],
  },
  ...{
    za: ['en', 'en-gb'],
    fr: ['fr'],
    be: ['fr', 'nl'],
    ch: ['de'],
    ca: ['fr'],
    de: ['de'],
    at: ['de'],
  },
  ...{ es: ['es'], latam: ['es'], it: ['it'], pt: ['pt'], br: ['pt-br'], nl: ['nl'], pl: ['pl'] },
  ...{ cz: ['cs'], ro: ['ro'], se: ['sv'], ru: ['ru'], ua: ['uk'], gr: ['el'], il: ['he'] },
};
const ARABIC = 'ara eg iq ma sy dz ae bh jo kw lb ly mr om ps qa sa sd tn ye'.split(' ');

function languagesOfLayout(id) {
  if (/^ca\(eng/.test(id) || /^in\(eng/.test(id)) return ['en'];
  if (/^ch\(fr/.test(id)) return ['fr'];
  const base = baseOf(id);
  return ARABIC.includes(base) ? ['ar'] : (ofKeyboard[base] ?? null);
}

/** The languages of these keyboards, each one once. */
export const spellLanguages = (layouts) => [
  ...new Set(layouts.flatMap((id) => languagesOfLayout(id) ?? [])),
];
/** The keyboards whose language cannot be checked at all. */
export const withoutSpelling = (layouts) => layouts.filter((id) => !languagesOfLayout(id));

/** Without the signs for vowels, without the line that makes a word longer, and with a plain '. */
export const plainWord = (word) =>
  word.replace(/[\u064b-\u065f\u0670\u0640]/g, '').replaceAll('’', "'");

const CHUNK = /\S+/g;
const WORD = /\p{L}[\p{L}\p{M}\u0640]*(?:['’-]\p{L}[\p{L}\p{M}\u0640]*)*/gu;
/** Addresses, names of files, numbers with letters, code, and names such as @one and #two. */
const NO_PROSE =
  /[\d_@#\\<>{}[\]=`|~$%^*+]|:\/\/|::|^www\.|^[("'“«]*(?:\.{0,2}\/|\.\p{L})|\/.*\/|\p{L}\.\p{L}|\p{L}\(|\p{L}:\p{L}/u;
const LONGEST = 40;

function isChecked(word) {
  if (word.length < 2 || word.length > LONGEST) return false;
  const small = word.toLowerCase();
  if (small !== word) {
    // "NASA" and "iPhone" are names. "Rock-n-Roll" has one capital letter in each part.
    if (word.split(/['-]/).some((part) => part.slice(1) !== part.slice(1).toLowerCase()))
      return false;
  }
  // People stretch words: "sooo", "جميييل".
  return !/(.)\1\1/u.test(small);
}

/** [{ at, end, word }], where `word` is what is looked up. */
export function wordsIn(text) {
  const found = [];
  for (const { 0: chunk, index } of text.matchAll(CHUNK)) {
    if (NO_PROSE.test(chunk)) continue;
    for (const { 0: raw, index: at } of chunk.matchAll(WORD)) {
      const word = plainWord(raw);
      if (isChecked(word)) found.push({ at: index + at, end: index + at + raw.length, word });
    }
  }
  return found;
}

/** The word around a place in the text, also one that is not checked, or null. */
export function wordAt(text, place) {
  const from = Math.max(0, text.lastIndexOf('\n', place - 1) + 1, place - 200);
  for (const { 0: raw, index } of text.slice(from, place + 200).matchAll(WORD)) {
    const at = from + index;
    if (at <= place && place <= at + raw.length)
      return { at, end: at + raw.length, word: plainWord(raw) };
  }
  return null;
}

/** A name keeps its capital letter in the suggestions. */
export const likeWord = (suggestion, word) =>
  word[0] !== word[0].toLowerCase()
    ? suggestion[0].toUpperCase() + suggestion.slice(1)
    : suggestion;
