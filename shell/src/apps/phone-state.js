/** What all parts of Phone share: what the bridge said last, and what the window shows. */
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { ask } from '../data/phone-ask.js';
import { phonesOf } from '../data/phone.js';
import { notify } from '../shell/notifications.js';
import { openWindow, renderWindow, windows } from '../shell/windows.js';

export const app = {
  /** null until the bridge answered, and `problem` when it could not. */
  data: null,
  problem: '',
  /** What the window shows: 'device', 'add', 'nearby', 'link' or 'hotspot'. */
  page: '',
  device: '',
  /** The part of a device: 'overview', 'messages', 'calls' or 'notices'. */
  tab: 'overview',
};

export const phones = () => (app.data ? phonesOf(app.data.devices) : []);
/** The phone that the window shows. Each of its links leads to it. */
export const phoneOf = (id) => phones().find(({ wifi, blue }) => [wifi?.id, blue?.id].includes(id));
export const current = () => (app.page === 'device' ? phoneOf(app.device) : null);

export const draw = () => renderWindow('phone');
export const isOpen = () => windows.has('phone');

export const fail =
  (title) =>
  ({ message }) =>
    notify('phone', title, message);

/** Asks for something that changes the state. The new state comes as news. */
export const tellPhone = (title, name, about) => ask(name, about).catch(fail(title));

export function show(page, device = '', tab = 'overview') {
  Object.assign(app, { page, device, tab });
  draw();
}

/** Brings the window to the front, for a message that somebody clicked. */
export function reveal(page, device, tab) {
  Object.assign(app, { page, device: device ?? '', tab: tab ?? 'overview' });
  openWindow('phone');
  draw();
}

/** A page with a picture, a title and a few words, for places that are still empty. */
export const emptyPage = (icon, title, text, buttons = '') =>
  `<div class="phone-empty">${symbol(icon, 1.3)}<h2>${title}</h2><p>${text}</p>${buttons ? `<div>${buttons}</div>` : ''}</div>`;

export const button = (action, value, label, { primary = false, disabled = false } = {}) =>
  `<button class="text-button ${primary ? 'primary' : ''}" ${on(action, value)} ${disabled ? 'disabled' : ''}>${esc(label)}</button>`;
