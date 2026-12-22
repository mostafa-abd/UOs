import { registerActions, runAction } from '../core/actions.js';
import { on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { fileIcon, folderIcon, symbol } from '../art/icons.js';
import { thumbnail } from '../art/wallpapers.js';
import { folders } from '../data/folders.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { notify } from '../shell/notifications.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const state = { current: 'home', back: [], forward: [] };

const kinds = { folder: 'Folder', installer: 'Windows app', picture: 'Image', file: 'Document' };

function picture(item) {
  if (item.kind === 'folder') return folderIcon(item.target);
  if (item.kind === 'installer') return fileIcon('EXE', '#0a6ae0');
  if (item.kind === 'picture') return `<img src="${thumbnail(item.target)}" alt="">`;
  return fileIcon(item.label, item.color);
}

const entry = (item, index) =>
  `<button ${on('files:open', index)}>${picture(item)}<span>${item.name}</span>${prefs.filesView === 'list' ? `<small>${item.size ?? '--'}</small><small>${kinds[item.kind]}</small>` : ''}</button>`;

const place = (id) => ({
  action: 'files:go',
  value: id,
  name: folders[id].name,
  icon: symbol(id),
  selected: id === state.current,
});

function render() {
  const { name, items } = folders[state.current];
  const list = prefs.filesView === 'list';
  const head = list
    ? '<div class="list-head"><span>Name</span><small>Size</small><small>Kind</small></div>'
    : '';
  return {
    title: name,
    leading: toolGroup([
      { action: 'files:back', label: 'Back', icon: 'back', disabled: !state.back.length },
      {
        action: 'files:forward',
        label: 'Forward',
        icon: 'forward',
        disabled: !state.forward.length,
      },
    ]),
    tools:
      toolGroup([
        { action: 'files:view', value: 'icons', label: 'Icons', icon: 'grid', pressed: !list },
        { action: 'files:view', value: 'list', label: 'List', icon: 'list', pressed: list },
      ]) + toolGroup([{ action: 'search', label: 'Search', icon: 'search' }]),
    sidebar: sidebarNav(
      navGroup('Favorites', ['documents', 'downloads', 'pictures'].map(place)) +
        navGroup('Locations', ['home', 'trash'].map(place)),
    ),
    body: items.length
      ? `${head}<div class="${list ? 'file-list' : 'file-grid'}">${items.map(entry).join('')}</div>`
      : '<p class="empty">No items</p>',
    footer: `<footer class="status">${items.length} item${items.length === 1 ? '' : 's'}</footer>`,
  };
}

function goTo(id) {
  if (id !== state.current) {
    state.back.push(state.current);
    state.forward = [];
    state.current = id;
  }
  openWindow('files');
  renderWindow('files');
}

function step(from, to) {
  if (!from.length) return;
  to.push(state.current);
  state.current = from.pop();
  renderWindow('files');
}

function openItem(index) {
  const item = folders[state.current].items[index];
  if (item.kind === 'folder') return goTo(item.target);
  if (item.kind === 'installer') return runAction('installer:open', item.target);
  if (item.kind === 'picture') return runAction('photos:show', item.target);
  notify('files', item.name, 'Documents cannot be opened in this prototype.');
}

export const files = {
  render,
  init: () =>
    registerActions({
      'files:go': goTo,
      'files:back': () => step(state.back, state.forward),
      'files:forward': () => step(state.forward, state.back),
      'files:open': openItem,
      'files:view': (view) => setPref('filesView', view),
    }),
};
