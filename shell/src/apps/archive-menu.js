/** Compress and Extract in the menus of Files and of the desktop. */
import { registerActions } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { system } from '../core/system.js';
import { baseName, formats, hasInside, isArchive, nameFor } from '../data/archives.js';
import { diskOf, findItem, folders, holderOf, placeOf } from '../data/folders.js';
import { item as row, submenu } from '../shell/menu.js';
import { askOptions } from './archive-dialogs.js';
import { chooseFolder } from './file-dialog.js';
import { notify } from '../shell/notifications.js';
import {
  closeArchive,
  compress,
  nameIn,
  onlyOnSystem,
  openArchive,
  showNew,
  takeOut,
  tell,
} from './archive-work.js';

const canPack = (item) => item && item.kind !== 'app';
const isPacked = (item) => canPack(item) && item.kind !== 'folder' && isArchive(item.name);

/** One row for the usual kind of archive. */
export const packRow = (refs) =>
  refs.map(findItem).every(canPack) && placeOf(refs[0]) !== 'trash'
    ? row('Compress', 'archives:compress', `zip=${refs[0]}`, { icon: 'archive' })
    : '';

/** The rows for the chosen items. `refs` can hold one or many. */
export function archiveItems(refs) {
  const items = refs.map(findItem);
  const [ref] = refs;
  if (!refs.length || !items.every(canPack) || placeOf(ref) === 'trash') return '';
  const packed = items.every(isPacked);
  const one = refs.length === 1 && items[0];
  const into = one ? `Extract to “${esc(baseName(one.name))}”` : 'Extract Each to a Folder';
  return (
    (packed
      ? row(into, 'archives:extract', `folder=${ref}`, { icon: 'archive' }) +
        row('Extract Here', 'archives:extract', `here=${ref}`) +
        row('Extract to…', 'archives:extract', `ask=${ref}`)
      : '') +
    (one && one.path && !packed && hasInside(one.name)
      ? row('Show Contents', 'archives:open', one.path)
      : '') +
    submenu(
      'Compress',
      formats
        .filter(({ id }) => !['tar.xz', 'tar.zst'].includes(id))
        .map(({ id, name }) => row(name, 'archives:compress', `${id}=${ref}`))
        .join('') + `<hr>${row('Options…', 'archives:compress', `options=${ref}`)}`,
      packed ? {} : { icon: 'archive' },
    )
  );
}

/** A disk that can only be read takes nothing, so what is new goes to Downloads. */
const placeFor = (ref) =>
  folders[diskOf(holderOf(ref))?.readOnly ? 'downloads' : holderOf(ref)].path;

/** Chooses what is new, or says where it is when that is another folder. */
async function show(names, to, ref, select) {
  const refs = await showNew(to, names);
  if (to === folders[placeOf(ref)]?.path) return select(refs);
  const what = names.length === 1 ? `“${names[0]}” is` : `${names.length} items are`;
  notify('archives', 'Done', `${what} now in ${nameIn(to) || 'Home'}.`);
}

async function pack(format, refs, select) {
  const items = refs.map(findItem).filter(Boolean);
  const title = items.length === 1 ? `“${items[0].name}”` : `${items.length} items`;
  try {
    let options = { name: nameFor(items), format, level: 1, to: placeFor(refs[0]) };
    if (format === 'options') options = await askOptions(items, system ? options.to : 'home');
    if (!options) return;
    const paths = items.map(({ path }) => path);
    const names = await compress(paths, options, `Compressing ${title}`);
    await show(names, options.to, refs[0], select);
  } catch (error) {
    tell(items.length === 1 ? items[0].name : title, error);
  }
}

async function unpack(way, refs, select) {
  const items = refs.map(findItem).filter(isPacked);
  if (!items.length) return;
  if (!system) return void attempt(items[0].name, onlyOnSystem);
  const to =
    way === 'ask' ? await chooseFolder(placeFor(refs[0]), 'Extract Here') : placeFor(refs[0]);
  if (to === null) return;
  const made = [];
  const done = new Set();
  for (const { name, path } of items)
    await attempt(name, async () => {
      const about = await openArchive(path, { forAll: true });
      // Several parts of one archive can be chosen together.
      if (!done.has(about.name)) made.push(...(await takeOut(about, to, { own: way !== 'here' })));
      done.add(about.name);
      closeArchive(about.id);
    });
  if (made.length) await show(made, to, refs[0], select);
}

const attempt = async (name, work) => {
  try {
    await work();
  } catch (error) {
    tell(name, error);
  }
};

/** `targets(ref)` returns everything that is chosen, and `select(refs)` chooses what is new. */
export function initArchiveMenu({ targets, select }) {
  const split = (value) => [
    value.slice(0, value.indexOf('=')),
    value.slice(value.indexOf('=') + 1),
  ];
  registerActions({
    'archives:compress': (value) => {
      const [format, ref] = split(value);
      pack(format, targets(ref), select);
    },
    'archives:extract': (value) => {
      const [way, ref] = split(value);
      unpack(way, targets(ref), select);
    },
  });
}
