/**
 * Quick Actions for pictures: turn them, save them in another format, and make one PDF of
 * several. The computer does the work, see system/src/picture_work.rs.
 */
import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { createFile, findItem, folders, giveMark, holderOf, placeOf } from '../data/folders.js';
import { item as row, line, submenu } from '../shell/menu.js';

const formats = { jpg: 'JPEG', png: 'PNG', webp: 'WebP' };
const drawings = /\.(svg|ico|avif|heic|heif)$/i;
const other = { left: 'right', right: 'left' };

/** Whether the point of every picture can be read. Drawings and a few new formats cannot. */
const canWork = (refs) =>
  Boolean(system) &&
  refs.every((ref) => {
    const item = findItem(ref);
    return item?.kind === 'picture' && item.path && !item.gone && !drawings.test(item.name);
  });

const turns = (action, ref) =>
  [
    ['left', 'Rotate Left', 'undo'],
    ['right', 'Rotate Right', 'redo'],
  ].map(([way, label, icon]) => ({ label, icon, action, value: `${way}=${ref}` }));

/** `closed` says that nothing new fits into the folder. */
export function quickMenu(ref, refs, { fixed, closed }) {
  if (!canWork(refs)) return '';
  const already = (end) => refs.every((one) => findItem(one).name.toLowerCase().endsWith(end));
  return submenu(
    'Quick Actions',
    turns('files:turn', ref)
      .map(({ label, icon, action, value }) => row(label, action, value, { icon, disabled: fixed }))
      .join('') +
      line +
      Object.entries(formats)
        .map(([end, name]) =>
          row(`Convert to ${name}`, 'files:convert', `${end}=${ref}`, {
            disabled: closed || already(`.${end}`),
          }),
        )
        .join('') +
      line +
      row(
        refs.length > 1 ? `Make a PDF of ${refs.length} Pictures` : 'Make a PDF',
        'files:pdf',
        ref,
        {
          disabled: closed,
        },
      ),
  );
}

/** The two buttons below a picture in Get Info. */
export const turnButtons = (ref) =>
  canWork([ref]) && placeOf(ref) !== 'trash'
    ? `<div class="turns">${turns('files:turn', ref)
        .map(
          ({ label, icon, action, value }) =>
            `<button ${on(action, value)} aria-label="${label}" title="${label}">${symbol(icon, 2)}</button>`,
        )
        .join('')}</div>`
    : '';

/** `changeAll(refs, work, name, undo)` and `change(work, title, undo)` are those of files.js. */
export function initQuick({ targets, change, changeAll }) {
  registerActions({
    'files:turn': (value) => {
      const [way, ref] = value.split('=');
      const turn = (one, batch) => giveMark(one, 'turn', way, batch, other[way]);
      return changeAll(targets(ref), turn, 'Rotating', 'Rotate');
    },
    'files:convert': (value) => {
      const [end, ref] = value.split('=');
      const convert = (one, batch) =>
        createFile(
          holderOf(one),
          (path) => call('files.convert', findItem(one).path, path, end),
          batch,
        );
      return changeAll(targets(ref), convert, 'Converting', 'Convert');
    },
    'files:pdf': (ref) => {
      const refs = targets(ref);
      const paths = refs.map((one) => findItem(one).path);
      const make = (path) => call('files.pdf', paths, path);
      return change(
        (batch) => createFile(holderOf(ref), make, batch),
        folders[holderOf(ref)]?.name ?? 'New PDF',
        'New PDF',
      );
    },
  });
}
