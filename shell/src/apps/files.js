import { registerActions, runAction } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { appName } from '../data/apps.js';
import {
  createFolder,
  duplicateItem,
  emptyTrash,
  findItem,
  folders,
  isProtected,
  listApplications,
  parentOf,
  placeOf,
  putBack,
  refOf,
  renameItem,
  setTag,
  tags,
  trashItem,
} from '../data/folders.js';
import { systemApps } from '../data/system-apps.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item as menuItem, line } from '../shell/menu.js';
import { newTab, useTabs } from '../shell/tabs.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, layerIsOpen, openLayer } from '../shell/overlays.js';
import { getActive, openWindow, renderWindow, windows } from '../shell/windows.js';
import { kinds, largePreview, smallPicture, tagDot } from './previews.js';
import {
  closeQuickLook,
  onQuickLookMove,
  openQuickLook,
  quickLookIsOpen,
  stepQuickLook,
} from './quick-look.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const fresh = () => ({
  current: 'home',
  back: [],
  forward: [],
  selected: null,
  renaming: null,
});
const state = fresh();
let onChange = () => {};
let lastPick = { ref: null, time: 0 };

/** The desktop shows the same files and redraws when they change. */
export const onFilesChange = (listener) => (onChange = listener);

/** These places are made by the system, so nothing can be added to them. */
const closedPlaces = ['trash', 'applications'];

/* ---------- Drawing ---------- */

/** One file. The desktop and every view of the Files app use the same button. */
export function fileButton(place, item, extra = '') {
  const ref = refOf(place, item);
  const name =
    state.renaming === ref
      ? `<input class="rename" value="${esc(item.name)}" aria-label="New name" autocomplete="off" spellcheck="false">`
      : `<span>${tagDot(item)}${esc(item.name)}</span>`;
  // A field inside a button cannot take a space, so a file that is being renamed is a plain box.
  const tag = state.renaming === ref ? 'div' : 'button';
  return `<${tag} class="file ${ref === state.selected ? 'selected' : ''}" data-ref="${ref}" ${on('files:pick', ref)}>${smallPicture(item)}${name}${extra}</${tag}>`;
}

const selectedHere = () =>
  state.selected && placeOf(state.selected) === state.current ? findItem(state.selected) : null;

const views = {
  icons: (place) =>
    `<div class="file-grid">${folders[place].items.map((item) => fileButton(place, item)).join('')}</div>`,

  list: (place) =>
    `<div class="list-head"><span>Name</span><small>Size</small><small>Kind</small></div><div class="file-list">${folders[
      place
    ].items
      .map((item) =>
        fileButton(
          place,
          item,
          `<small>${item.size ?? '--'}</small><small>${kinds[item.kind]}</small>`,
        ),
      )
      .join('')}</div>`,

  columns(place) {
    const path = [place];
    while (parentOf(path[0])) path.unshift(parentOf(path[0]));
    const picked = selectedHere();
    const column = (id, i) =>
      `<div class="column" data-scroll="column-${i}">${folders[id].items
        .map((item) => {
          const inPath = item.kind === 'folder' && item.target === path[i + 1];
          const html = fileButton(id, item, item.kind === 'folder' ? symbol('chevron', 2) : '');
          return inPath ? html.replace('class="file', 'class="file in-path') : html;
        })
        .join('')}</div>`;
    const preview =
      picked && picked.kind !== 'folder'
        ? `<div class="column preview">${largePreview(picked)}<b>${esc(picked.name)}</b><small>${kinds[picked.kind]} · ${picked.size}</small></div>`
        : '';
    return `<div class="file-columns">${path.map(column).join('')}${preview}</div>`;
  },

  gallery(place) {
    const { items } = folders[place];
    const picked = selectedHere() ?? items[0];
    return `<div class="file-gallery"><div class="stage-view">${largePreview(picked)}</div><b>${esc(picked.name)}</b><div class="film">${items.map((item) => fileButton(place, item)).join('')}</div></div>`;
  },
};

const sidebarPlace = (id) => ({
  action: 'files:go',
  value: id,
  name: folders[id].name,
  icon: symbol(id),
  selected: id === state.current,
});

const viewButtons = [
  ['icons', 'Icons', 'grid'],
  ['list', 'List', 'list'],
  ['columns', 'Columns', 'columns'],
  ['gallery', 'Gallery', 'gallery'],
];

function render() {
  const { name, items } = folders[state.current];
  const inTrash = state.current === 'trash';
  return {
    className: 'files',
    title: esc(name),
    page: `${state.current} ${prefs.filesView}`,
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
      toolGroup(
        viewButtons.map(([value, label, icon]) => ({
          action: 'files:view',
          value,
          label,
          icon,
          pressed: prefs.filesView === value,
        })),
      ) +
      (inTrash
        ? `<button class="text-button" ${on('files:empty-ask')} ${items.length ? '' : 'disabled'}>Empty</button>`
        : toolGroup([
            {
              action: 'files:new',
              label: 'New Folder',
              icon: 'newFolder',
              disabled: closedPlaces.includes(state.current),
            },
          ])) +
      toolGroup([{ action: 'search', label: 'Search', icon: 'search' }]),
    sidebar: sidebarNav(
      navGroup(
        'Favorites',
        ['applications', 'desktop', 'documents', 'downloads', 'pictures'].map(sidebarPlace),
      ) + navGroup('Locations', ['home', 'trash'].map(sidebarPlace)),
    ),
    body:
      items.length || prefs.filesView === 'columns'
        ? (views[prefs.filesView] ?? views.icons)(state.current)
        : '<p class="empty">No items</p>',
    footer: `<footer class="status">${items.length} item${items.length === 1 ? '' : 's'}</footer>`,
  };
}

/* ---------- Moving around ---------- */

function goTo(id) {
  if (!folders[id]) return;
  if (id !== state.current) {
    state.back.push(state.current);
    state.forward = [];
    state.current = id;
    state.selected = null;
  }
  openWindow('files');
  renderWindow('files');
}

function step(from, to) {
  if (!from.length) return;
  to.push(state.current);
  state.current = from.pop();
  state.selected = null;
  renderWindow('files');
}

/** Goes to the folder that holds this one. */
function goUp() {
  const parent = parentOf(state.current) ?? (state.current === 'home' ? null : 'home');
  if (parent) goTo(parent);
}

function openItem(ref) {
  const item = findItem(ref);
  if (!item) return;
  if (placeOf(ref) === 'trash') return notify('files', item.name, 'Put this item back to open it.');
  if (item.kind === 'folder') return goTo(item.target);
  if (item.kind === 'app') return runAction('dock:open', item.target);
  if (item.kind === 'installer') return runAction('installer:open', item.target);
  if (item.kind === 'picture') return runAction('photos:show', item.target);
  openQuickLook(ref);
}

/* ---------- Selection ---------- */

export function select(ref) {
  state.selected = ref;
  const live = ['columns', 'gallery'].includes(prefs.filesView);
  if (ref && live && placeOf(ref) === state.current && $('[data-window="files"]'))
    renderWindow('files');
  $$('[data-ref]').forEach((node) => node.classList.toggle('selected', node.dataset.ref === ref));
}

/** One click selects and two open. A finger opens with one tap. */
function pick(ref) {
  if (state.renaming === ref) return;
  const now = performance.now();
  const again = lastPick.ref === ref && now - lastPick.time < 450;
  lastPick = { ref: again ? null : ref, time: now };
  if (again || matchMedia('(pointer: coarse)').matches) return openItem(ref);
  const item = findItem(ref);
  const inWindow = document.activeElement?.closest('[data-window="files"]');
  if (inWindow && prefs.filesView === 'columns') {
    const place = item.kind === 'folder' ? item.target : placeOf(ref);
    if (place !== state.current) goTo(place);
  }
  select(ref);
}

function stepSelection(key) {
  const nodes = $$(`[data-ref^="${placeOf(state.selected)}/"]`).filter((node) => node.offsetParent);
  const index = nodes.findIndex((node) => node.dataset.ref === state.selected);
  if (index < 0) return;
  const top = nodes[0].offsetTop;
  const inRow = nodes.filter((node) => node.offsetTop === top).length;
  const move = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -inRow, ArrowDown: inRow }[key];
  const next = nodes[index + move];
  if (!next) return;
  select(next.dataset.ref);
  $(`[data-ref="${next.dataset.ref}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

/* ---------- Changes ---------- */

function changed(ref = null) {
  state.selected = ref;
  if ($('[data-window="files"]')) renderWindow('files');
  onChange();
}

function startRename(ref) {
  const item = findItem(ref);
  if (!item || isProtected(item) || placeOf(ref) === 'trash') return;
  state.renaming = ref;
  changed(ref);
  const input = $('.rename');
  if (!input) return void (state.renaming = null);
  input.focus();
  const dot = item.kind === 'folder' ? -1 : item.name.lastIndexOf('.');
  input.setSelectionRange(0, dot > 0 ? dot : item.name.length);
}

function endRename(save) {
  const ref = state.renaming;
  if (!ref) return;
  const value = $('.rename')?.value ?? '';
  state.renaming = null;
  if (save) renameItem(ref, value);
  changed(ref);
}

const askEmpty = () =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Empty Trash"><h2>Delete the items in the Trash forever?</h2><p>You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('files:empty')}>Empty Trash</button></div></div>`,
    { dim: true },
  );

const newFolderIn = (place) => startRename(createFolder(place));

/* ---------- Menus and keys ---------- */

function fileMenu(ref) {
  const item = findItem(ref);
  if (!item) return null;
  select(ref);
  if (placeOf(ref) === 'trash')
    return (
      menuItem('Put Back', 'files:put-back', ref) +
      line +
      menuItem('Get Info', 'info:show', ref, { icon: 'info' }) +
      menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
      line +
      menuItem('Empty Trash…', 'files:empty-ask')
    );
  const fixed = isProtected(item);
  return (
    menuItem('Open', 'files:open', ref) +
    (item.kind === 'folder' ? menuItem('Open in New Tab', 'files:open-tab', item.target) : '') +
    line +
    menuItem('Move to Trash', 'files:trash', ref, {
      keys: '⌘⌫',
      icon: 'trash',
      disabled: fixed,
    }) +
    line +
    menuItem('Get Info', 'info:show', ref, { icon: 'info' }) +
    menuItem('Rename', 'files:rename', ref, { keys: '↩', disabled: fixed }) +
    menuItem('Duplicate', 'files:duplicate', ref, {
      keys: '⌘D',
      disabled: ['folder', 'app'].includes(item.kind),
    }) +
    menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
    (item.kind === 'app' ? '' : line + tagRow(item, ref))
  );
}

const tagRow = (item, ref) =>
  `<div class="tags">${Object.entries(tags)
    .map(
      ([id, [name, color]]) =>
        `<button ${on('files:tag', `${ref}=${id}`)} aria-label="${name}" aria-pressed="${item.tag === id}" style="--color:${color}"></button>`,
    )
    .join('')}</div>`;

const viewItems = () =>
  viewButtons
    .map(([id, name], i) =>
      menuItem(`as ${name}`, 'files:view', id, {
        checked: prefs.filesView === id,
        keys: `⌘${i + 1}`,
      }),
    )
    .join('');

const placeMenu = () =>
  menuItem('New Folder', 'files:new', '', { disabled: closedPlaces.includes(state.current) }) +
  line +
  viewItems();

/** The place under the pointer in the sidebar. */
const sidebarMenu = (place) =>
  menuItem('Open', 'files:go', place) + menuItem('Open in New Tab', 'files:open-tab', place);

const goItems = () =>
  menuItem('Back', 'files:back', '', { keys: '⌘[', disabled: !state.back.length }) +
  menuItem('Forward', 'files:forward', '', { keys: '⌘]', disabled: !state.forward.length }) +
  menuItem('Enclosing Folder', 'files:up', '', { keys: '⌘↑', disabled: state.current === 'home' }) +
  line +
  [
    ['documents', '⇧⌘O'],
    ['desktop', '⇧⌘D'],
    ['downloads', '⌥⌘L'],
    ['home', '⇧⌘H'],
    ['pictures', ''],
    ['applications', '⇧⌘A'],
    ['trash', ''],
  ]
    .map(([id, keys]) => menuItem(folders[id].name, 'files:go', id, { icon: id, keys }))
    .join('') +
  line +
  menuItem('Terminal', 'window:open', 'terminal', { icon: 'terminal' });

/** The menu bar while Files is in front. Its rows act on what is selected. */
function menus() {
  const ref = state.selected;
  const item = ref && findItem(ref);
  const none = !item;
  const fixed = none || isProtected(item) || placeOf(ref) === 'trash';
  const closed = closedPlaces.includes(state.current);
  return {
    app: menuItem('Empty Trash…', 'files:empty-ask', '', {
      keys: '⇧⌘⌫',
      icon: 'trash',
      disabled: !folders.trash.items.length,
    }),
    File:
      menuItem('New Files Window', 'files:window', '', { keys: '⌘N' }) +
      menuItem('New Folder', 'files:new', '', { keys: '⇧⌘N', disabled: closed }) +
      menuItem('New Tab', 'tabs:new', 'files', { keys: '⌘T' }) +
      menuItem('Open', 'files:open', ref ?? '', { keys: '⌘↓', disabled: none }) +
      line +
      menuItem('Get Info', 'info:show', ref ?? '', { keys: '⌘I', icon: 'info', disabled: none }) +
      menuItem('Rename', 'files:rename', ref ?? '', { disabled: fixed }) +
      menuItem('Duplicate', 'files:duplicate', ref ?? '', {
        keys: '⌘D',
        disabled: fixed || item.kind === 'folder',
      }) +
      menuItem('Quick Look', 'files:look', ref ?? '', {
        keys: '⌘Y',
        icon: 'eye',
        disabled: none,
      }) +
      line +
      menuItem('Move to Trash', 'files:trash', ref ?? '', {
        keys: '⌘⌫',
        icon: 'trash',
        disabled: fixed,
      }),
    Edit: menuItem('Find…', 'search', '', { keys: '⌘F' }),
    View: viewItems(),
    afterView: { Go: goItems() },
  };
}

function onKey(event) {
  if (state.renaming) {
    if (event.key === 'Enter') endRename(true);
    else if (event.key === 'Escape') endRename(false);
    else return;
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  if (quickLookIsOpen()) {
    const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    if (step) stepQuickLook(step);
    else if (event.key === ' ' || event.key === 'Escape') closeQuickLook();
    else return;
    event.preventDefault();
    return;
  }
  const ref = state.selected;
  const owner = ref && (placeOf(ref) === 'desktop' && getActive() !== 'files' ? null : 'files');
  if (!ref || !findItem(ref) || getActive() !== owner || layerIsOpen()) return;
  if (event.target.closest('input, textarea, [contenteditable]')) return;
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === ' ') openQuickLook(ref);
  else if (event.key === 'Enter') startRename(ref);
  else if (event.key === 'Delete') runAction('files:trash', ref);
  else if (event.key.startsWith('Arrow')) stepSelection(event.key);
  else return;
  event.preventDefault();
}

const STARTED = new Date();

/** Every app of this computer, by name. */
const allApps = () =>
  [
    ...Object.keys(systemApps).filter((id) => id !== 'apps' && !systemApps[id].hidden),
    ...prefs.installed,
  ]
    .map((id) => ({ id, kind: 'app', target: id, name: appName(id), size: '--', created: STARTED }))
    .sort((a, b) => a.name.localeCompare(b.name));

export const files = {
  render,
  menus,
  init() {
    listApplications(allApps);
    useTabs('files', {
      state,
      fresh,
      title: ({ current }) => folders[current]?.name ?? 'Files',
    });
    registerActions({
      'files:go': goTo,
      'files:back': () => step(state.back, state.forward),
      'files:forward': () => step(state.forward, state.back),
      'files:up': goUp,
      'files:pick': pick,
      'files:open': openItem,
      'files:open-tab': (place) => newTab('files', { current: place }),
      // One window holds everything, so another window is another tab in it.
      'files:window': () => (windows.has('files') ? newTab('files') : openWindow('files')),
      'files:view': (view) => setPref('filesView', view),
      'files:look': (ref) => (quickLookIsOpen() ? closeQuickLook() : openQuickLook(ref)),
      'files:new': (place) => {
        if (place === 'desktop') return newFolderIn('desktop');
        openWindow('files');
        newFolderIn(closedPlaces.includes(state.current) ? 'home' : state.current);
      },
      'files:rename': startRename,
      'files:duplicate': (ref) => changed(duplicateItem(ref)),
      'files:trash': (ref) => (trashItem(ref), changed()),
      'files:put-back': (ref) => (putBack(ref), changed()),
      'files:tag': (pair) => {
        const [ref, tag] = pair.split('=');
        setTag(ref, tag);
        changed(ref);
      },
      'files:empty-ask': askEmpty,
      'files:empty': () => (closeLayer(), emptyTrash(), changed()),
    });
    onQuickLookMove(select);
    addContextMenu('[data-ref]', (element) => fileMenu(element.dataset.ref));
    addContextMenu('[data-window="files"] .sidebar [data-action="files:go"]', (element) =>
      sidebarMenu(element.dataset.value),
    );
    addContextMenu('[data-window="files"] .body', placeMenu);
    // Before the shell's own keys, so that Escape first closes what is on top.
    document.addEventListener('keydown', onKey, true);
    document.addEventListener('pointerdown', ({ target }) => {
      if (state.renaming && !target.closest('.rename')) endRename(true);
      const empty = target.closest('[data-window="files"] .body') && !target.closest('[data-ref]');
      if (empty) select(null);
    });
  },
};
