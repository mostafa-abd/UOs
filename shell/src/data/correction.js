/**
 * Puts a wrong word right when it ends. Only a word that is one small step away from a frequent one
 * is changed. The lists in shell/words know which of these must stay, see scripts/words.py. The
 * same rules are in system/src/correct.rs.
 */

const KEYS = {
  ar: ['ذضصثقفغعهخحجد', 'شسيبلاتنمكط', 'ئءؤرىةوزظ'],
  en: ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'],
};
const SHORTEST_SLIP = 5;
/** People write these twice to stretch a word: "كبيير". */
const STRETCHED = new Set('اويى');

/** The keys beside each one, also in the rows above and below, which begin further right. */
function keysBeside(rows) {
  const places = rows.flatMap((keys, row) =>
    [...keys].map((key, at) => ({ key, row, x: at + row * 0.4 })),
  );
  const isBeside = (one, other) => {
    const x = Math.abs(one.x - other.x);
    const rowsAway = Math.abs(one.row - other.row);
    return one !== other && ((!rowsAway && x < 1.5) || (rowsAway === 1 && x < 0.7));
  };
  return new Map(
    places.map((one) => [
      one.key,
      places.filter((other) => isBeside(one, other)).map(({ key }) => key),
    ]),
  );
}

/** What is the same for people in a hurry: every alef, and ه with ة, ى with ي at the end. */
export const fold = (word) => word.replace(/[أإآ]/g, 'ا').replace(/ى$/, 'ي').replace(/ة$/, 'ه');

/**
 * Reads a file of shell/words: frequent words up to "|", less frequent ones, those with ~ where
 * another alef or end makes another good word, then what stays as it is, and special mistakes.
 */
export function readWords(text, language) {
  const [words, leave, pairs] = text.split('\n');
  const rank = new Map();
  const folds = new Map();
  let slips = 0;
  for (const one of words.split(' ')) {
    if (one === '|') {
      slips = rank.size;
      continue;
    }
    const isLoose = one[0] === '~';
    const word = isLoose ? one.slice(1) : one;
    rank.set(word, rank.size);
    if (!isLoose && language === 'ar') folds.set(fold(word), word);
  }
  return {
    rank,
    /** So many of the first words are frequent enough for missed keys. */
    slips,
    folds,
    leave: new Set(leave.split(' ')),
    pairs: new Map(pairs ? pairs.split('\t').map((pair) => pair.split('=')) : []),
    beside: keysBeside(KEYS[language]),
  };
}

/** The most frequent word that fingers can have missed like this. */
function afterSlip(word, { rank, slips, beside }) {
  if (word.length < SHORTEST_SLIP) return null;
  let best = null;
  let first = slips;
  const look = (other) => {
    if (other.length < SHORTEST_SLIP || !(rank.get(other) < first)) return;
    first = rank.get(other);
    best = other;
  };
  for (let at = 0; at < word.length; at++) {
    const [letter, next] = [word[at], word[at + 1]];
    const [start, rest] = [word.slice(0, at), word.slice(at + 1)];
    if (letter === next && at + 2 < word.length && !STRETCHED.has(letter)) look(start + rest);
    if (!at) continue;
    if (next && letter !== next) look(start + next + letter + word.slice(at + 2));
    for (const other of beside.get(letter) ?? []) look(start + other + rest);
  }
  return best;
}

/** What a word should be when the mistake is clear, or null. */
export function rightWord(word, lists) {
  const { rank, folds, leave, pairs } = lists;
  if (pairs.has(word)) return pairs.get(word);
  if (leave.has(word) || rank.has(word)) return null;
  return folds.get(fold(word)) ?? afterSlip(word, lists);
}

// A word stands alone: not in an address, a file name, a number or code. A dot ends an Arabic word
// at once, but an English one only with the space after it, because "teh.com" has one too.
const ARABIC =
  /(?:^|[\s([{«"'“‘])((?:[ء-غف-ي]+ )?)([ء-غف-ي]+)([.,!?;:…)\]}»"”'’،؛؟]*(?:\s|[.,!?:…،؛؟]))$/u;
const ENGLISH = /(^|[\s([{"'“‘])([A-Za-z]+(?:['’][A-Za-z]+)?)([.,!?;:…)\]}"”'’]*(?:\s|[,!?]))$/u;
const STARTS = /(?:^|[.!?…\n])\s*["'“‘(]*$/u;

function arabicAt(before, lists, learned) {
  const [, first = '', word, end] = before.match(ARABIC) ?? [];
  if (!word) return null;
  const both = first && lists.pairs.get(first + word);
  if (both && !learned.has(first + word))
    return { word: first + word, gone: first + word + end, text: both + end };
  const right = !learned.has(word) && rightWord(word, lists);
  return right ? { word, gone: word + end, text: right + end } : null;
}

function englishAt(before, lists, learned) {
  const [, , word, end] = before.match(ENGLISH) ?? [];
  if (!word) return null;
  const plain = word.replace('’', "'");
  const small = plain.toLowerCase();
  // Names have a capital letter, and so has the first word of a sentence. "USA" and "iPhone" stay.
  const isCapital = plain[0] !== small[0];
  if (plain.slice(1) !== small.slice(1)) return null;
  if (isCapital && !STARTS.test(before.slice(0, -(word + end).length))) return null;
  if (learned.has(small)) return null;
  const right = rightWord(small, lists);
  if (!right || right === small) return null;
  const text = isCapital ? right[0].toUpperCase() + right.slice(1) : right;
  return { word: small, gone: word + end, text: text + end };
}

/**
 * `before` is the text up to the cursor, `all` the lists by language, and `learned` a Set of what
 * stays as it is. Answers with the word, what goes away and what comes, or null.
 */
export function correctionAt(before, all, learned = new Set()) {
  // Longer than any word with its signs.
  const near = before.slice(-120);
  return (
    (all.ar && arabicAt(near, all.ar, learned)) ||
    (all.en && englishAt(near, all.en, learned)) ||
    null
  );
}
