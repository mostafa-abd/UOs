/** What the app "Phone" knows about devices, conversations and calls, without anything to see. */
import { dateText, timeText } from '../core/region.js';
import { isSameNumber } from './vcard.js';

/** What a linked device may do here, in the order of the settings. */
export const abilities = [
  ['files', 'Files', 'Send files and pages to each other'],
  ['messages', 'Messages', 'Read and answer text messages here'],
  ['calls', 'Calls', 'View, answer and make calls'],
  ['contacts', 'Contacts', 'Show names instead of numbers'],
  ['notifications', 'Notifications', 'Show notifications of apps on the phone'],
  ['media', 'Music', 'See and control what is playing'],
  ['clipboard', 'Clipboard', 'Send copied text to each other'],
  ['browse', 'Pictures and folders', 'Open the files of the phone in Files'],
  ['find', 'Find', 'Ring each other to find a device'],
];

function decode(text = '') {
  try {
    return decodeURIComponent(text);
  } catch {
    return '';
  }
}

/**
 * The number and the text of a link such as "tel:+20-10-0000" or "sms:+2010?body=Hello", or null.
 * Codes that change settings of a phone, such as "*#21#", are not numbers of people.
 */
export function readLink(link) {
  const [, kind, place, query] = /^(tel|sms):([^?;,]*)[^?]*\??(.*)$/is.exec(link) ?? [];
  const number = decode(place).replace(/[\s().-]/g, '');
  if (!/^\+?\d{2,20}$/.test(number)) return null;
  return {
    number,
    write: kind.toLowerCase() === 'sms',
    text: new URLSearchParams(query).get('body') ?? '',
  };
}

export const isApple = ({ name }) => /\b(iphone|ipad|ipod)\b/i.test(name);

const same = (one, two) => one.name.trim().toLowerCase() === two.name.trim().toLowerCase();

/**
 * The linked devices. A phone that is linked over Wi-Fi and over Bluetooth is one phone for its
 * user: { id, name, kind, wifi, blue, near, battery, can }. `wifi` and `blue` are its two links.
 */
export function phonesOf(devices) {
  const phones = [];
  for (const device of devices.filter(({ linked }) => linked)) {
    const part = device.bluetooth ? 'blue' : 'wifi';
    const other = phones.find((phone) => !phone[part] && same(phone, device));
    if (other) other[part] = device;
    else phones.push({ name: device.name, wifi: null, blue: null, [part]: device });
  }
  return phones.map((phone) => {
    const main = phone.wifi ?? phone.blue;
    const links = [phone.wifi, phone.blue].filter(Boolean);
    return {
      ...phone,
      id: main.id,
      kind: main.kind,
      near: links.some(({ near }) => near),
      battery: batteryOf(phone),
    };
  });
}

function batteryOf({ wifi, blue }) {
  const known = wifi?.near && wifi.talk?.battery;
  if (known?.charge != null) return known;
  return blue?.near && blue.battery != null ? { charge: blue.battery, charging: false } : null;
}

/** The link that does something best: over Wi-Fi when both can. Null when none can now. */
export function linkFor(phone, ability, first = 'wifi') {
  const order = first === 'wifi' ? [phone.wifi, phone.blue] : [phone.blue, phone.wifi];
  const can = (link) =>
    link?.near && !link.off?.includes(ability) && (link.can ?? []).includes(ability);
  return order.find(can) ?? null;
}

/** Conversations with something new, which is the number that Messages has in the dock. */
export const unreadTexts = ({ devices }) =>
  devices.reduce((sum, { talk }) => sum + (talk?.unread ?? 0), 0);

/* ---------- Words ---------- */

export function stateLine(phone) {
  if (!phone.near) return 'Not connected';
  const ways = [phone.wifi?.near && 'Wi-Fi', phone.blue?.near && 'Bluetooth'].filter(Boolean);
  return `Connected over ${ways.join(' and ')}`;
}

export const batteryLine = (battery) =>
  battery ? `${battery.charge}%${battery.charging ? ', charging' : ''}` : '';

const sameDay = (one, two) => one.toDateString() === two.toDateString();

/** 14:05 today, Tue in the last days, and 3 Mar before that. */
export function shortTime(time, now = new Date()) {
  if (!time) return '';
  const date = new Date(time);
  if (sameDay(date, now)) return clock(date);
  const days = (now - date) / 864e5;
  if (days >= 0 && days < 6) return dateText(date, { weekday: 'short' });
  const year = date.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' };
  return dateText(date, { day: 'numeric', month: 'short', ...year });
}

export const clock = (date) => timeText(new Date(date));

/** The line above the messages of another day. */
export function dayLine(time, now = new Date()) {
  const date = new Date(time);
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (sameDay(date, now)) return 'Today';
  if (sameDay(date, yesterday)) return 'Yesterday';
  return dateText(date, { weekday: 'long', day: 'numeric', month: 'long' });
}

export const talkTime = (seconds) => {
  const parts = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  const shown = parts[0] ? parts : parts.slice(1);
  return shown.map((part, i) => (i ? String(part).padStart(2, '0') : part)).join(':');
};

export const namesOf = (people) =>
  people.map(({ name, number }) => name || number).join(', ') || 'Unknown';

export const initialsOf = (name) => {
  const words = name.match(/\p{L}[\p{L}'-]*/gu) ?? [];
  return [words[0], words.length > 1 ? words.at(-1) : '']
    .map((word) => [...(word ?? '')][0] ?? '')
    .join('')
    .toUpperCase();
};

/** The same name always gets the same color. */
export const hueOf = (name) =>
  [...name].reduce((sum, char) => sum * 31 + char.codePointAt(0), 7) % 360;

/* ---------- Numbers ---------- */

/** The same people, however their numbers are written. */
export const samePeople = (one, two) =>
  one.length === two.length && one.every((a) => two.some((b) => a === b || isSameNumber(a, b)));

/** The clock of a phone can be a bit behind. */
const BEHIND = 600_000;
/** Whether a message that was sent here is among those of the phone. `known` were there before. */
export const arrived = ({ text, date, known }, messages) =>
  messages.some(
    (one) =>
      one.out && one.text.trim() === text && one.date > date - BEHIND && !known.includes(one.id),
  );

export const digits = (number) => String(number).replace(/[^\d+*#]/g, '');

/** What somebody typed as a receiver: a number, or nothing. */
export function numberIn(text) {
  const number = digits(text);
  return /^[\d\s()+*#./-]+$/.test(text.trim()) && number.replace(/\D/g, '').length > 2
    ? number
    : '';
}

/** People whose name or number has what was typed. */
export function findPeople(people, text, most = 200) {
  const words = text.trim().toLowerCase();
  const number = digits(words);
  const fits = (person) =>
    person.name.toLowerCase().includes(words) ||
    (number.length > 1 && person.numbers.some((one) => digits(one).includes(number)));
  return (words ? people.filter(fits) : people).slice(0, most);
}

/** How much of a transfer is done, from 0 to 100. */
export const progress = ({ done, size, state }) =>
  state === 'done' ? 100 : size ? Math.min(100, Math.floor((done / size) * 100)) : 0;
