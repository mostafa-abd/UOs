/**
 * Encrypts single notes. One password is for all of them. It opens a random secret, and that one
 * encrypts the text, so another password does not touch the text. A recovery key opens it as well.
 *
 * Everything that is needed to open a note again lies in the note itself:
 * { id, text: its first line, locked: { iv, box, ring, format, pictures } }. `format` is the one of
 * the encrypted text, and `pictures` are the names of its pictures, so nobody throws them away. So no reset, copy or older version of
 * the system can part them.
 */
import { linesOf, picturesIn, plainLines, textOf } from '../core/note-text.js';
import { randomNumber } from './passwords.js';

export const WRONG_PASSWORD = 'This is not the password for locked notes';
export const WRONG_KEY = 'This is not the recovery key for locked notes';
export const DAMAGED = 'This note is damaged, and its text cannot be read';

/** How often a password is mixed, so that guessing is slow. Each ring says its own number. */
const ROUNDS = 600_000;
const LETTERS = 'BCDEFHJKLNPRSTUX';

const text = new TextEncoder();
/** Letter by letter: a function takes only so many values at once, and a note can be long. */
const toText = (bytes) =>
  btoa(new Uint8Array(bytes).reduce((all, byte) => all + String.fromCharCode(byte), ''));
const toBytes = (field) => Uint8Array.from(atob(field), (letter) => letter.charCodeAt(0));
const random = (size) => crypto.getRandomValues(new Uint8Array(size));
/** What somebody typed from paper: the dashes and the size of the letters do not matter. */
const plainKey = (key) => key.toUpperCase().replace(/[^A-Z]/g, '');

/** 160 random bits, in the same form as the key of an encrypted disk. */
export const makeKey = () =>
  Array.from({ length: 8 }, () =>
    Array.from({ length: 5 }, () => LETTERS[randomNumber(LETTERS.length)]).join(''),
  ).join('-');

const toCipher = (bytes) =>
  crypto.subtle.importKey('raw', bytes, 'AES-GCM', false, ['encrypt', 'decrypt']);

/** A name belongs to each box, so one can never be put in the place of another. */
async function close(cipher, name, bytes) {
  const iv = random(12);
  const how = { name: 'AES-GCM', iv, additionalData: text.encode(name) };
  return { iv: toText(iv), box: toText(await crypto.subtle.encrypt(how, cipher, bytes)) };
}

const open = (cipher, name, { iv, box }) =>
  crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: toBytes(iv), additionalData: text.encode(name) },
    cipher,
    toBytes(box),
  );

async function mix(words, salt, rounds) {
  const start = await crypto.subtle.importKey('raw', text.encode(words), 'PBKDF2', false, [
    'deriveBits',
  ]);
  const how = { name: 'PBKDF2', hash: 'SHA-256', salt, iterations: rounds };
  return toCipher(await crypto.subtle.deriveBits(how, start, 256));
}

async function wrap(secret, name, words, rounds) {
  const salt = random(16);
  const sealed = await close(await mix(words, salt, rounds), name, secret);
  return { salt: toText(salt), rounds, ...sealed };
}

async function unwrap(ring, { password, key }) {
  const [name, words] =
    key == null ? ['password', password.normalize('NFC')] : ['recovery', plainKey(key)];
  const { salt, rounds, ...sealed } = ring[name];
  try {
    return await open(await mix(words, toBytes(salt), rounds), name, sealed);
  } catch {
    throw new Error(key == null ? WRONG_PASSWORD : WRONG_KEY);
  }
}

/** The first password. Answers with { ring, cipher }. The ring is safe to keep, the cipher is not. */
export async function makeRing(password, key, rounds = ROUNDS) {
  const secret = random(32);
  const ring = {
    password: await wrap(secret, 'password', password.normalize('NFC'), rounds),
    recovery: await wrap(secret, 'recovery', plainKey(key), rounds),
  };
  return { ring, cipher: await toCipher(secret) };
}

/** `with` is { password } or { key }. The cipher cannot be read out again. */
export const openRing = async (ring, way) => toCipher(await unwrap(ring, way));

/** Another password for the same secret, so every note that has it stays as it is. */
export async function changePassword(ring, way, next) {
  const secret = await unwrap(ring, way);
  return {
    ...ring,
    password: await wrap(secret, 'password', next.normalize('NFC'), ring.password.rounds),
  };
}

/** The first line can be read by everybody. The list of notes would be useless without it. */
export const titleIn = (words, format) =>
  plainLines({ text: words, format })
    .map((line) => (format ? line.replace(/^ *(?:[•☐☑] |\d+\. )/, '') : line).trim())
    .find(Boolean) ?? '';

/** A locked note with this text. */
export async function seal(cipher, ring, id, words, format) {
  const pictures = picturesIn({ text: words, format });
  return {
    id,
    text: titleIn(words, format),
    locked: {
      ...(await close(cipher, `note ${id}`, text.encode(words))),
      ring,
      ...(format && { format }),
      ...(pictures.length && { pictures }),
    },
  };
}

/** The whole text of a locked note. */
export async function unseal(cipher, { id, locked }) {
  try {
    return new TextDecoder().decode(await open(cipher, `note ${id}`, locked));
  } catch {
    throw new Error(DAMAGED);
  }
}

/**
 * The whole text of an opened note. An older version of the system knows no locked notes: it shows
 * the first line, and somebody can write below it there. Those words come to the end.
 */
export function withLater(words, shown, format) {
  if (['', titleIn(words, format)].includes(shown.trim())) return words;
  // Signs that were typed there are only signs.
  return `${words}\n\n${format ? textOf(linesOf({ text: shown })) : shown}`;
}
