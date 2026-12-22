import { registerActions } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { findItem, folders, placeOf, tags } from '../data/folders.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { countItems, kinds, largePreview, smallPicture } from './previews.js';

/** The Get Info window of a file. */
let ref = null;

const line = (name, value) => `<div><dt>${name}:</dt><dd>${value}</dd></div>`;

export const info = {
  render() {
    const item = findItem(ref);
    if (!item) return { className: 'info', title: 'Info', body: '<p class="empty">Not found</p>' };
    const size = item.kind === 'folder' ? countItems(item.target) : (item.size ?? '--');
    const created = item.created.toLocaleString('en-US', {
      dateStyle: 'long',
      timeStyle: 'short',
    });
    return {
      className: 'info',
      title: `${esc(item.name)} Info`,
      body: `<header>${smallPicture(item)}<div><b>${esc(item.name)}</b><small>${size}</small></div></header>
        <details open><summary>General</summary><dl>${line('Kind', kinds[item.kind])}${line('Size', size)}${line('Where', `Home › ${esc(folders[placeOf(ref)].name)}`)}${line('Created', created)}${line('Tag', item.tag ? tags[item.tag][0] : 'None')}</dl></details>
        <details open><summary>Preview</summary><div class="preview">${largePreview(item)}</div></details>`,
    };
  },
  init: () =>
    registerActions({
      'info:show': (value) => {
        ref = value;
        openWindow('info');
        renderWindow('info');
      },
    }),
};
