/**
 * What the computer hears about the services of Messages anyway: the title of the window of each,
 * and the notifications that its page sends to the system. The pages themselves are never read.
 */
import { prefs } from '../core/prefs.js';
import { messengers } from './messengers.js';

/** Marks that say which way a text runs, in front of a number. */
const MARKS = /^[\u200e\u200f\u202a-\u202e\u2066-\u2069\s]+/;

/**
 * How many messages wait, as the title of the page says it: "(3) WhatsApp" is 3. True when there
 * is something new and no number, such as "• Discord" or "* general", and 0 for nothing.
 */
export function newIn(title) {
  const words = String(title ?? '').replace(MARKS, '');
  const [, number] = /^[([]\s*(\d{1,5})\+?\s*[)\]]/.exec(words) ?? [];
  if (number) return Number(number);
  return /^[•●*!]\s/.test(words);
}

const plainHost = (host) => host.toLowerCase().replace(/^www\./, '');
const hostsOf = ({ page, hosts = [] }) => [new URL(page).hostname, ...hosts].map(plainHost);

/** The service with this address, if the user has it. */
const serviceAt = (host) =>
  messengers.find(
    (service) => prefs.installed.includes(service.id) && hostsOf(service).includes(plainHost(host)),
  );

/**
 * The browser puts the address of the page above the text of each notification. Returns the id of
 * the service and the text without that line, or null when the page is no service of Messages.
 */
export function fromService(text) {
  const [, host, words] =
    /^\s*(?:https:\/\/)?([\w-]+(?:\.[\w-]+)+)\s*(?:\n+([\s\S]*))?$/.exec(text ?? '') ?? [];
  const service = host && serviceAt(host);
  return service ? { app: service.id, text: (words ?? '').trim() } : null;
}

/* ---------- The last line of each ---------- */

/** By service: { title, text, time }. Only in memory, and gone when the computer turns off. */
const last = new Map();
const listeners = [];
export const onServiceNews = (listener) => listeners.push(listener);
export const lastOf = (id) => last.get(id) ?? null;

export function heardService(id, { title, text }, time = Date.now()) {
  last.set(id, { title, text, time });
  listeners.forEach((listener) => listener(id));
}

export function forgetService(id) {
  if (last.delete(id)) listeners.forEach((listener) => listener(id));
}

/** Those that stay open in the background. One that is gone does not count. */
export const awakeServices = () =>
  prefs.messagesAwake.filter(
    (id) => prefs.installed.includes(id) && messengers.some((service) => service.id === id),
  );
export const isService = (id) => messengers.some((service) => service.id === id);
