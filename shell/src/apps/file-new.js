/** New files and folders: small documents, what lies in Templates, and a folder for the selection. */
import { registerActions, runAction } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { call, system } from '../core/system.js';
import {
  createFile,
  createFolder,
  findItem,
  finishBatch,
  fitsInto,
  holderOf,
  moveItem,
  newBatch,
} from '../data/folders.js';
import { item as menuItem, line, submenu } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';

/** The kinds of the bridge, see system/src/fresh/. */
const kinds = {
  text: ['Text', 'documents'],
  document: ['Document', 'documents'],
  table: ['Table', 'grid'],
  slides: ['Presentation', 'desktop'],
  markdown: ['Markdown', 'hash'],
  empty: ['Empty File', ''],
};

/** What the user put into Templates: { name, kind }. */
let templates = [];
export const readTemplates = () =>
  system
    ? call('files.templates').then(
        (list) => (templates = list),
        () => {},
      )
    : null;

const bare = (name) => name.replace(/(.)\.[^.]+$/, '$1');

/** The rows for a new item. They stand in the menu of a folder, of the desktop and in the menu bar. */
export function newFileMenu(place, disabled = false) {
  readTemplates();
  const row = ([kind, [name]]) => menuItem(name, 'files:new-file', `${kind}=${place}`);
  const own = templates.map(({ name, kind }) =>
    menuItem(
      esc(kind === 'folder' ? name : bare(name)),
      'files:new-file',
      `template=${place}=${name}`,
    ),
  );
  return submenu(
    'New File',
    Object.entries(kinds).map(row).join('') +
      (own.length ? line + own.join('') : '') +
      (system ? line + menuItem('Templates Folder', 'files:templates') : ''),
    { disabled },
  );
}

/** A folder for what is chosen, as on a Mac. */
export const gatherRow = (ref, refs, disabled) =>
  refs.length > 1
    ? menuItem(`New Folder with ${refs.length} Items`, 'files:gather', ref, {
        icon: 'newFolder',
        disabled,
      })
    : '';

/** Makes the folder and moves the items into it. Answers with the reference of the folder. */
export async function gather(refs, batch) {
  const place = holderOf(refs[0]);
  const first = newBatch();
  await createFolder(place, first, 'New Folder with Items');
  const [folder] = await finishBatch(first);
  batch.steps.push(...first.steps);
  batch.title = 'New Folder with Items';
  const { target } = findItem(folder);
  for (const one of refs) if (fitsInto(findItem(one), target)) await moveItem(one, target, batch);
  return folder;
}

/** `change`, `targets`, `select` and `startRename` are those of files.js. */
export function initNewFiles({ change, targets, select, startRename, place: open }) {
  readTemplates();
  registerActions({
    async 'files:new-file'(value) {
      const [kind, place, ...name] = value.split('=');
      const target = place || open();
      const ref = await change(
        (batch) => createFile(target, kind, batch, name.join('=')),
        'New File',
        'New File',
      );
      if (ref) startRename(ref);
    },
    async 'files:gather'(ref) {
      const refs = targets(ref);
      let folder = null;
      await change(async (batch) => (folder = await gather(refs, batch)), 'New Folder', 'Move');
      if (!findItem(folder)) return;
      select([folder]);
      startRename(folder);
    },
    async 'files:templates'() {
      try {
        const path = await call('files.templatesFolder');
        runAction('files:open-path', path);
        if (!templates.length)
          notify(
            'files',
            'Templates',
            'Items that you place in this folder are offered as new files.',
          );
      } catch ({ message }) {
        notify('files', 'Templates', message);
      }
    },
  });
}
