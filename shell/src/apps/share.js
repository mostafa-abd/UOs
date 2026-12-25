/** The Share menu. Files, the desktop, Quick Look, Photos and Text Editor all have the same one. */
import { system } from '../core/system.js';
import { fitsMail, fitsNote } from '../data/sharing.js';
import { item, line, submenu } from '../shell/menu.js';
import { sendRows } from './phone-share.js';

/** `files` are { path, name, kind, bytes }. Only what is on the computer can be shared. */
export function shareRows(files) {
  if (!system || !files.length || !files.every(({ path }) => path)) return '';
  const about = JSON.stringify(files.map(({ path, name, bytes }) => ({ path, name, size: bytes })));
  const apps =
    (fitsMail(files) ? item('Mail', 'mail:with-files', about, { icon: 'compose' }) : '') +
    (fitsNote(files) ? item('Notes', 'notes:with-files', about, { icon: 'documents' }) : '');
  return apps + (apps ? line : '') + sendRows(files.map(({ path }) => path));
}

export function shareMenu(files) {
  const rows = shareRows(files);
  return rows && submenu('Share', rows, { icon: 'share' });
}
