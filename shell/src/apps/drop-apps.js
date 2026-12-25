/** Windows of the shell that take files which are dropped on them, from Files or from other apps. */
import { runAction } from '../core/actions.js';
import { fitsMail, fitsNote } from '../data/sharing.js';

const asList = (files) =>
  JSON.stringify(files.map(({ path, name, bytes }) => ({ path, name, size: bytes })));

/** `fits(files)` and `give(files)` get { path, name, kind, bytes }. */
const ZONES = [
  {
    at: '[data-of="mail"] .compose',
    fits: fitsMail,
    give: (files) => runAction('mail:add-files', asList(files)),
  },
  {
    at: '[data-of="notes"] .note-text[contenteditable="true"]',
    fits: fitsNote,
    give: (files) => runAction('notes:add-files', asList(files)),
  },
  {
    at: '[data-of="editor"] .body',
    fits: (files) => files.length <= 10 && files.every(({ kind }) => kind === 'text'),
    give: (files) => files.forEach(({ path }) => runAction('editor:open', path)),
  },
];

/** The window under this element that takes files: { node, fits, give }, or null. */
export function appZoneAt(under) {
  for (const { at, ...zone } of ZONES) {
    const node = under?.closest(at);
    if (node) return { node, ...zone };
  }
  return null;
}
