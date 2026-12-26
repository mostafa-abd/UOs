/** What the Share menu can do with files, by what they are: { path, name, kind, bytes }. */
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { messengers } from './messengers.js';

/** A longer text is no note any more. */
const LONGEST_NOTE = 200_000;
const PICTURE = /\.(png|jpe?g|gif|webp|avif|bmp|svg)$/i;
const TEXT = /\.(txt|md)$/i;
/** So many pictures fit into one note at a time. */
const MOST_PICTURES = 20;

/** A phone takes a text message of up to 5000 letters. */
const LONGEST_MESSAGE = 5000;

const isFile = ({ kind, bytes }) => kind !== 'folder' && bytes !== undefined;

/** Files can go along with a letter. Folders have to be compressed first. */
export const fitsMail = (files) => files.length > 0 && files.every(isFile);

/** A note takes pictures, or the words of one text. */
export const fitsNote = (files) =>
  fitsMail(files) &&
  ((files.length <= MOST_PICTURES && files.every(({ name }) => PICTURE.test(name))) ||
    (files.length === 1 && TEXT.test(files[0].name) && files[0].bytes <= LONGEST_NOTE));

export const isNoteText = ({ name }) => TEXT.test(name);

/**
 * The words of one short text can be a text message. Pictures cannot: KDE Connect on the phone
 * takes them, but they do not arrive (bugs.kde.org 514727).
 */
export const fitsMessage = (files) =>
  fitsMail(files) &&
  files.length === 1 &&
  isNoteText(files[0]) &&
  files[0].bytes <= LONGEST_MESSAGE;
export const isMessage = (text) => text.trim() !== '' && text.length <= LONGEST_MESSAGE;

/* ---------- Messengers ---------- */

/** The services that are used on this computer. */
export const usedMessengers = () =>
  system ? messengers.filter(({ id }) => prefs.installed.includes(id)) : [];
export const messengerOf = (id) => messengers.find((service) => service.id === id);

const isLink = (text) => /^https?:\/\/\S+$/i.test(text);

/**
 * Where a service takes a text and asks who gets it. wa.me and t.me lead to these pages too, after a
 * page that asks for a program. The other services have no such address.
 */
const addresses = {
  wa: (text) => `https://web.whatsapp.com/send/?text=${encodeURIComponent(text)}`,
  'web-telegram': (text) =>
    `https://web.telegram.org/k/#?tgaddr=${encodeURIComponent(`tg://msg_url?${isLink(text) ? 'url' : 'text'}=${encodeURIComponent(text)}`)}`,
};
/** Servers refuse longer ones. */
const LONGEST_ADDRESS = 6000;

/** The address that hands a text to a service, or nothing when it has to be pasted there. */
export function shareAddress(id, text) {
  const address = addresses[id]?.(text.trim()) ?? '';
  return address.length <= LONGEST_ADDRESS ? address : '';
}
