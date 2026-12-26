/** The menu of a file that is shown outside of the Files app: in the dock and in its folders. */
import { registerActions, runAction } from '../core/actions.js';
import { findByPath, findItem, LAUNCHER, pathOf, titleOf } from '../data/folders.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item as row, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { askName } from './file-ask.js';
import { smallPicture } from './previews.js';

/** The rows that open a folder somewhere else. */
export const openRows = (place) =>
  row('Open in New Window', 'files:window', place) +
  row('Open in New Tab', 'files:open-tab', place);

/** The rows that work with a path. The item is looked for when one of them is chosen. */
export const pathRows = (path, isFolder) =>
  row('Open', 'files:open-path', path) +
  (isFolder
    ? row('Open in New Window', 'files:at-path', `window=${path}`) +
      row('Open in New Tab', 'files:at-path', `open-tab=${path}`)
    : '') +
  row('Show in Files', 'files:show-path', path) +
  line +
  row('Rename…', 'files:at-path', `rename=${path}`, { icon: 'pen' }) +
  row('Change Icon…', 'files:at-path', `icon=${path}`, { icon: 'album' }) +
  row('Get Info', 'files:at-path', `info=${path}`, { icon: 'info' }) +
  row('Copy Path', 'files:at-path', `copy-path=${path}`);

/** `canRename(ref)` and `giveName(ref, name)` are those of the Files app. */
export function initFileRows({ canRename, giveName }) {
  async function rename(ref) {
    // A folder of the system says why it keeps its name.
    if (!canRename(ref)) return runAction('files:rename', ref);
    const item = findItem(ref);
    const title = titleOf(item);
    const name = await askName({
      art: smallPicture(item),
      title: `Rename “${title}”`,
      text: 'The item will have this name everywhere.',
      value: title,
      longest: 200,
    });
    // The end of a launcher is not shown.
    if (name) giveName(ref, title === item.name ? name : `${name}${LAUNCHER}`);
  }
  registerActions({
    'files:at-path': async (value) => {
      const at = value.indexOf('=');
      const path = value.slice(at + 1);
      const ref = await findByPath(path);
      if (!ref) return notify('files', path.split('/').at(-1), 'It no longer exists.');
      const what = value.slice(0, at);
      const { target } = findItem(ref);
      if (what === 'rename') rename(ref);
      else if (['window', 'open-tab'].includes(what)) runAction(`files:${what}`, target);
      else if (['icon', 'info', 'copy-path', 'trash'].includes(what))
        runAction(`files:${what}`, ref);
    },
  });
  addContextMenu('#stack [data-action="files:open-one"]', ({ dataset }) => {
    if (!findItem(dataset.value)) return null;
    const path = pathOf(dataset.value);
    return (
      pathRows(path, findItem(dataset.value).kind === 'folder') +
      line +
      row('Move to Trash', 'files:at-path', `trash=${path}`, { icon: 'trash' })
    );
  });
}
