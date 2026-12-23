import { registerActions } from '../core/actions.js';
import { esc } from '../core/dom.js';
import {
  findItem,
  isLoaded,
  onFoldersChange,
  placeOf,
  refreshFolders,
  tags,
  wayTo,
} from '../data/folders.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { countItems, kindOf, largePreview, smallPicture } from './previews.js';

/** The Get Info window of a file. */
let ref = null;

const line = (name, value) => `<div><dt>${name}:</dt><dd>${value}</dd></div>`;

export const info = {
  render() {
    const item = findItem(ref);
    if (!item) return { className: 'info', title: 'Info', body: '<p class="empty">Not found</p>' };
    const size = item.kind === 'folder' ? countItems(item.target) : (item.size ?? '--');
    const time = (date) => date.toLocaleString('en-US', { dateStyle: 'long', timeStyle: 'short' });
    return {
      className: 'info',
      title: `${esc(item.name)} Info`,
      body: `<header>${smallPicture(item)}<div><b>${esc(item.name)}</b><small>${size}</small></div></header>
        <details open><summary>General</summary><dl>${line('Kind', kindOf(item))}${line('Size', size)}${line('Where', esc(wayTo(placeOf(ref))))}${line('Created', time(item.created))}${item.modified ? line('Modified', time(item.modified)) : ''}${line('Tag', tags[item.tag]?.[0] ?? 'None')}</dl></details>
        <details open><summary>Preview</summary><div class="preview">${largePreview(item)}</div></details>`,
    };
  },
  init() {
    // The number of items in a folder and the text of a file arrive a moment later.
    onFoldersChange(() => renderWindow('info'));
    registerActions({
      /** The disk with this path is leaving. */
      'info:leave': (path) => {
        if (!findItem(ref)?.path?.startsWith(`${path}/`)) return;
        ref = null;
        renderWindow('info');
      },
      'info:show': (value) => {
        ref = value;
        openWindow('info');
        renderWindow('info');
        const { target, kind } = findItem(value) ?? {};
        if (kind === 'folder' && target && !isLoaded(target)) refreshFolders(target);
      },
    });
  },
};
