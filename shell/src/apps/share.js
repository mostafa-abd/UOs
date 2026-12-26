/** The Share menu. Files, the desktop, Quick Look, Photos and Text Editor all have the same one. */
import { registerActions, runAction } from '../core/actions.js';
import { call, system } from '../core/system.js';
import { linkFor } from '../data/phone.js';
import { openApp } from '../data/real-apps.js';
import {
  fitsMail,
  fitsMessage,
  fitsNote,
  isMessage,
  messengerOf,
  shareAddress,
  usedMessengers,
} from '../data/sharing.js';
import { openFile } from '../data/text-files.js';
import { throughDoor } from '../shell/app-lock.js';
import { item, line, submenu } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { sendRows } from './phone-share.js';
import { phones } from './phone-state.js';

/** Only what is on the computer can be shared. `files` are { path, name, kind, bytes }. */
const areHere = (files) => system && files.length > 0 && files.every((file) => file?.path);
const tell = (files) =>
  JSON.stringify(files.map(({ path, name, bytes }) => ({ path, name, size: bytes })));

/** A row for a new letter with the files, or nothing when Mail cannot take them. */
export const letterRow = (files, name = 'Mail') =>
  areHere(files) && fitsMail(files)
    ? item(name, 'mail:with-files', tell(files), { icon: 'compose' })
    : '';

/** Whether a linked phone can send a text message now. */
export const canText = () => phones().some((phone) => linkFor(phone, 'messages'));

/** Text messages, and the messengers that are used here. */
function messageRows(files) {
  const paths = files.map(({ path }) => path);
  const text = canText() && fitsMessage(files);
  return (
    (text ? item('Text Message', 'share:sms-file', paths[0], { icon: 'phone' }) : '') +
    (fitsMail(files)
      ? usedMessengers()
          .map(({ id, name }) =>
            item(name, 'share:files', JSON.stringify({ id, paths }), { icon: 'bubble' }),
          )
          .join('')
      : '')
  );
}

export function shareRows(files) {
  if (!areHere(files)) return '';
  const apps =
    letterRow(files) +
    (fitsNote(files) ? item('Notes', 'notes:with-files', tell(files), { icon: 'documents' }) : '') +
    messageRows(files);
  return apps + (apps ? line : '') + sendRows(files.map(({ path }) => path));
}

export function shareMenu(files) {
  const rows = shareRows(files);
  return rows && submenu('Share', rows, { icon: 'share' });
}

/* ---------- Handing over ---------- */

/** Opens a service. It asks who gets it there, and nothing is sent before that. */
async function openService({ id, name }, { address = '', ready = '' }) {
  try {
    await throughDoor(() => openApp(id, address));
    if (ready) notify('messages', name, ready);
  } catch ({ message }) {
    notify('messages', `${name} did not open`, message);
  }
}

/** No page of a service can be given a file, but all of them take one that is pasted. */
async function shareFiles({ id, paths }) {
  const service = messengerOf(id);
  try {
    await call('files.toClipboard', paths, true);
  } catch ({ message }) {
    return notify('messages', 'Not copied', message);
  }
  const ready =
    paths.length === 1
      ? 'The file is ready to be pasted into a chat.'
      : 'The files are ready to be pasted into a chat.';
  return openService(service, { ready });
}

async function shareText(id, text) {
  const service = messengerOf(id);
  const address = shareAddress(id, text);
  if (address) return openService(service, { address });
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    return notify('messages', 'Not copied', 'The text could not be copied.');
  }
  return openService(service, { ready: 'The text is ready to be pasted into a chat.' });
}

function sendMessage(text) {
  if (isMessage(text)) return runAction('messages:new-sms', text);
  return notify('messages', 'No text message', 'The text is empty or too long for a message.');
}

export const initShare = () =>
  registerActions({
    'share:files': (value) => shareFiles(JSON.parse(value)),
    'share:text'(value) {
      const { id, text } = JSON.parse(value);
      return shareText(id, text);
    },
    'share:sms': sendMessage,
    'share:sms-file': (path) =>
      openFile(path).then(
        ({ text }) => sendMessage(text),
        ({ message }) => notify('messages', 'The file did not open', message),
      ),
  });
