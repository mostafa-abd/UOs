/** Strong passwords: makes them, and says how good one is that somebody typed. */

const VOWELS = 'aeiou';
/** Without letters that look like another one. */
const CONSONANTS = 'bcdfghjkmnpqrstvwxz';

/** A number below `most`. Every one is as likely as the others. */
export function randomNumber(most) {
  const field = new Uint32Array(1);
  const top = Math.floor(2 ** 32 / most) * most;
  do crypto.getRandomValues(field);
  while (field[0] >= top);
  return field[0] % most;
}
const oneOf = (letters) => letters[randomNumber(letters.length)];

/**
 * Three groups that can be said, such as "tibRok-suvni7-kodfam": one letter is a capital and one is
 * a digit, which every website asks for. More than 65 bits are random.
 */
export function makePassword() {
  const syllable = () => oneOf(CONSONANTS) + oneOf(VOWELS) + oneOf(CONSONANTS);
  const letters = [...Array(6)].map(syllable).join('').split('');
  const digit = randomNumber(6) * 3 + 2;
  letters[digit] = String(2 + randomNumber(8));
  let capital = randomNumber(17);
  if (capital >= digit) capital += 1;
  letters[capital] = letters[capital].toUpperCase();
  const text = letters.join('');
  return [text.slice(0, 6), text.slice(6, 12), text.slice(12)].join('-');
}

/** What people choose most, and what programs therefore try first. */
const COMMON =
  /pass|qwer|asdf|zxcv|azer|1234|2345|3456|4567|5678|6789|9876|8765|4321|0000|1111|abc|admin|letme|welcome|login|iloveyou|monkey|dragon|football|secret|master|hello|universal|سمسم|مرحبا/i;

/** How many tries a password needs, as a power of two. Rough, and never too high on purpose. */
export function bitsOf(text) {
  const letters = [...text];
  const kinds = [
    [/[a-z]/, 26],
    [/[A-Z]/, 26],
    [/[0-9]/, 10],
    [/[ -/:-@[-`{-~]/, 33],
    [/[^ -~]/, 40],
  ];
  const size = kinds.reduce((sum, [kind, count]) => sum + (kind.test(text) ? count : 0), 0);
  // A letter that repeats the last one, or is the next one after it, adds almost nothing.
  const news = letters.filter((letter, at) => {
    const step = letter.codePointAt(0) - (letters[at - 1]?.codePointAt(0) ?? -9);
    return Math.abs(step) > 1;
  }).length;
  const variety = Math.min(news, new Set(letters).size * 2);
  const words = (text.match(new RegExp(COMMON, 'gi')) ?? []).join('').length;
  const years = (text.match(/(19|20)\d\d/g) ?? []).length * 3;
  return Math.max(0, variety - words - years) * Math.log2(size || 1);
}

/** Level 0 to 3 and what it means for a folder or a disk that somebody took away. */
export function strengthOf(text) {
  if (!text) return { level: 0, label: '' };
  const bits = bitsOf(text);
  if (bits < 36) return { level: 1, label: 'Weak. A program can guess it' };
  if (bits < 60) return { level: 2, label: 'Good. Longer is better' };
  return { level: 3, label: 'Strong' };
}
