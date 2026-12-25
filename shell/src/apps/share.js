/** The Share menu. Files, the desktop, Quick Look, Photos and Text Editor all have the same one. */
import { system } from '../core/system.js';
import { fitsMail, fitsNote } from '../data/sharing.js';
import { item, line, submenu } from '../shell/menu.js';
import { sendRows } from './phone-share.js';

/** Only what is on the computer can be shared. `files` are { path, name, kind, bytes }. */
const areHere = (files) => system && files.length > 0 && files.every((file) => file?.path);
const tell = (files) =>
  JSON.stringify(files.map(({ path, name, bytes }) => ({ path, name, size: bytes })));

/** A row for a new letter with the files, or nothing when Mail cannot take them. */
export const letterRow = (files, name = 'Mail') =>
  areHere(files) && fitsMail(files)
    ? item(name, 'mail:with-files', tell(files), { icon: 'compose' })
    : '';

export function shareRows(files) {
  if (!areHere(files)) return '';
  const apps =
    letterRow(files) +
    (fitsNote(files) ? item('Notes', 'notes:with-files', tell(files), { icon: 'documents' }) : '');
  return apps + (apps ? line : '') + sendRows(files.map(({ path }) => path));
}

export function shareMenu(files) {
  const rows = shareRows(files);
  return rows && submenu('Share', rows, { icon: 'share' });
}
