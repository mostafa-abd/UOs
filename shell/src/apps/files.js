import { registerActions, runAction } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { exactKeysOf, keysOf } from '../core/keys.js';
import { prefs, setPref } from '../core/prefs.js';
import { keysFor } from '../core/shortcuts.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { plainName } from '../data/apps.js';
import { goBack, nextRedo, nextUndo, remember } from '../data/file-undo.js';
import {
  createFolder,
  diskOf,
  emptyTrash,
  eraseItem,
  findItem,
  findByPath,
  finishBatch,
  folders,
  forgetBelow,
  isLoaded,
  isProtected,
  isTaken,
  LAUNCHER,
  listApplications,
  makeAlias,
  newBatch,
  onFoldersChange,
  parentOf,
  placeAt,
  placeOf,
  putBack,
  refOf,
  refreshFolders,
  renameItem,
  reverse,
  setTag,
  tags,
  titleOf,
  trashItem,
} from '../data/folders.js';
import { formatBytes } from '../data/home-files.js';
import { click, keepOnly, nothing, only } from '../data/selection.js';
import { systemApps } from '../data/system-apps.js';
import { isAppHidden } from '../data/hidden.js';
import { CLOSED } from '../data/vaults.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item as menuItem, line } from '../shell/menu.js';
import { newTab, useTabs } from '../shell/tabs.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, layerIsOpen, openLayer } from '../shell/overlays.js';
import { getActive, openWindow, renderWindow, windows } from '../shell/windows.js';
import { archiveItems, initArchiveMenu } from './archive-menu.js';
import { pastItem } from './past.js';
import { aliasItems, announceFiles, followFile, initAliases, openStandIn } from './file-alias.js';
import { dragBox } from './file-box.js';
import { diskMenu, diskRows, initDisks } from './file-disks.js';
import { carry, initCopies } from './file-copy.js';
import { initFileDrag } from './file-drag.js';
import { initFacts, refreshFacts } from './file-facts.js';
import { iconRow, initIcons } from './file-icons.js';
import {
  fromOthers,
  initMore,
  mailRow,
  moreRows,
  pasteAsFile,
  shareFiles,
  terminalRow,
} from './file-more.js';
import { gatherRow, initNewFiles, newFileMenu } from './file-new.js';
import { initQuick, quickMenu } from './file-quick.js';
import { initFileRows } from './file-rows.js';
import {
  askEnd,
  askNames,
  askOther,
  explainFixed,
  initRename,
  nameApp,
  renameAll,
} from './file-rename.js';
import { openFile, openWithMenu } from './open-with.js';
import { sendMenu } from './phone-share.js';
import { kindOf, largePreview, markOf, smallPicture, tagDot } from './previews.js';
import {
  closeQuickLook,
  onQuickLookMove,
  openQuickLook,
  quickLookIsOpen,
  stepQuickLook,
} from './quick-look.js';
import { initSlowClick } from './slow-click.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';
import { hideFolderItem, initHiding } from './hiding.js';
import { closedView, initVaults, openAround, openFolder, placeRow, vaultItems } from './vault.js';

/** So many items are opened at once. */
const MOST = 10;

const fresh = () => ({
  current: 'home',
  back: [],
  forward: [],
  chosen: nothing,
  renaming: null,
});
const state = fresh();
let onChange = () => {};
let lastPick = { ref: null, time: 0 };
/** The keys that were held during the last click. */
let held = {};
/** The items that Paste puts into another folder: { refs, cut }. */
let clipboard = null;
/** Shown at the bottom of the window while a long change runs. */
let working = '';
/** Items that wait for the answer whether they may be deleted for good. */
let doomed = [];

const lead = () => state.chosen.lead;
/** What a menu or a key acts on: everything that is chosen, or an item that is not among it. */
const targets = (ref) => (state.chosen.refs.includes(ref) ? state.chosen.refs : ref ? [ref] : []);
/** The name of an item, or how many there are. */
const nameOf = (refs) =>
  refs.length > 1 ? `${refs.length} items` : (findItem(refs[0])?.name ?? 'Files');

/** The desktop shows the same files and redraws when they change. */
export const onFilesChange = (listener) => (onChange = listener);
/** Puts icons on the desktop where they were dropped. */
let placeOnDesktop = () => {};
export const setPlacing = (place) => (placeOnDesktop = place);
/** Puts an app into a folder. */
export let addApp = () => {};

/** These places are made by the system, so nothing can be added to them. */
const closedPlaces = ['trash', 'applications'];
const isClosed = (place) =>
  !folders[place] || closedPlaces.includes(place) || Boolean(diskOf(place)?.readOnly);
/** A disk can be gone from one moment to the next, and what was shown of it with it. */
const stay = (place) => (folders[place] ? place : 'home');

/* ---------- Drawing ---------- */

/** One file. The desktop and every view of the Files app use the same button. */
export function fileButton(place, item, extra = '') {
  const ref = refOf(place, item);
  const name =
    state.renaming === ref
      ? `<input class="rename" value="${esc(titleOf(item))}" aria-label="New name" autocomplete="off" spellcheck="false">`
      : `<span>${tagDot(item)}${esc(titleOf(item))}</span>`;
  // A field inside a button cannot take a space, so a file that is being renamed is a plain box.
  const tag = state.renaming === ref ? 'div' : 'button';
  return `<${tag} class="file ${state.chosen.refs.includes(ref) ? 'selected' : ''}" data-ref="${ref}" ${on('files:pick', ref)}>${smallPicture(item)}${name}${extra}</${tag}>`;
}

const selectedHere = () => (lead() && placeOf(lead()) === state.current ? findItem(lead()) : null);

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
          `<small>${item.size ?? '--'}</small><small>${kindOf(item)}</small>`,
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
    const many = state.chosen.refs.length > 1;
    const preview = many
      ? `<div class="column preview"><b>${state.chosen.refs.length} items</b></div>`
      : picked && picked.kind !== 'folder'
        ? `<div class="column preview">${largePreview(picked)}<b>${esc(titleOf(picked))}</b><small>${kindOf(picked)} · ${picked.size}</small></div>`
        : '';
    return `<div class="file-columns">${path.map(column).join('')}${preview}</div>`;
  },

  gallery(place) {
    const { items } = folders[place];
    const picked = selectedHere() ?? items[0];
    return `<div class="file-gallery"><div class="stage-view">${largePreview(picked)}</div><b>${esc(titleOf(picked))}</b><div class="film">${items.map((item) => fileButton(place, item)).join('')}</div></div>`;
  },
};

const sidebarPlace = (id) => ({
  action: 'files:go',
  value: id,
  name: folders[id].name,
  icon: symbol(markOf(id)),
  selected: id === state.current,
});

const viewButtons = [
  ['icons', 'Icons', 'grid'],
  ['list', 'List', 'list'],
  ['columns', 'Columns', 'columns'],
  ['gallery', 'Gallery', 'gallery'],
];

/** What a folder shows when there is nothing to list. */
function emptyText() {
  const { error, path } = folders[state.current];
  if (error === CLOSED) return closedView(path);
  if (error) return esc(error);
  return isLoaded(state.current) ? 'No items' : 'Opening…';
}

function statusText() {
  if (working) return working;
  if (folders[state.current].error === CLOSED) return 'Locked';
  const { items } = folders[state.current];
  const chosen = state.chosen.refs.filter((ref) => placeOf(ref) === state.current).map(findItem);
  if (chosen.length) {
    // The size of a folder is not known without a walk through all of it.
    const isKnown = chosen.every((item) => item?.bytes !== undefined);
    const size = isKnown
      ? `, ${formatBytes(chosen.reduce((sum, { bytes }) => sum + bytes, 0))}`
      : '';
    return `${chosen.length} of ${items.length} selected${size}`;
  }
  const fixed = diskOf(state.current)?.readOnly ? ', can only be read' : '';
  return `${items.length} item${items.length === 1 ? '' : 's'}${fixed}`;
}

function showStatus() {
  const node = $('[data-window="files"] .status');
  if (node) node.textContent = statusText();
}

/** In a folder that was opened with its password, one click locks it again. */
function lockTool() {
  const around = openAround(state.current);
  if (!around) return '';
  const label = `Lock “${esc(around.name)}” now`;
  return toolGroup([{ action: 'vault:close', value: esc(around.path), label, icon: 'unlock' }]);
}

function render() {
  state.current = stay(state.current);
  const { name, items, error } = folders[state.current];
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
              disabled: isClosed(state.current),
            },
          ])) +
      lockTool() +
      toolGroup([{ action: 'search', label: 'Search', icon: 'search' }]),
    sidebar: sidebarNav(
      navGroup(
        'Favorites',
        ['applications', 'desktop', 'documents', 'downloads', 'pictures', 'music', 'videos']
          .filter((id) => folders[id])
          .map(sidebarPlace),
      ) +
        navGroup('Locations', [
          sidebarPlace('home'),
          ...diskRows(state.current),
          sidebarPlace('trash'),
        ]),
    ),
    body:
      items.length || (prefs.filesView === 'columns' && !error)
        ? (views[prefs.filesView] ?? views.icons)(state.current)
        : `<p class="empty">${emptyText()}</p>`,
    footer: `<footer class="status">${statusText()}</footer>`,
  };
}

/* ---------- Moving around ---------- */

/** Reads the folder in front again, and with it the folders that the columns show. */
function refreshShown(...more) {
  const shown = [...more];
  for (let place = state.current; place; place = parentOf(place)) shown.push(place);
  return refreshFolders(...shown);
}

function goTo(id) {
  if (!folders[id]) return;
  if (id !== state.current) {
    state.back.push(state.current);
    state.forward = [];
    state.current = id;
    state.chosen = nothing;
  }
  openWindow('files');
  renderWindow('files');
  refreshShown();
}

function step(from, to) {
  while (from.length && !folders[from.at(-1)]) from.pop();
  if (!from.length) return renderWindow('files');
  to.push(state.current);
  state.current = from.pop();
  state.chosen = nothing;
  renderWindow('files');
  refreshShown();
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
  if (openStandIn(ref)) return;
  if (item.lock === 'locked') return runAction('vault:open', item.path);
  if (item.kind === 'folder') return goTo(item.target);
  if (item.kind === 'app') return runAction('dock:open', item.target);
  if (item.path) return openFile(ref);
  if (item.kind === 'installer') return runAction('installer:open', item.target);
  if (item.kind === 'picture') return runAction('photos:show', item.target);
  if (item.label === 'TXT') return runAction('editor:open', `${placeOf(ref)}/${item.name}`);
  openQuickLook(ref);
}

/** Opens a file or folder that is known by its path, also when its folder was never opened. */
async function openPath(path) {
  const ref = await findByPath(path);
  if (ref) return openItem(ref);
  if (placeAt(path)) return goTo(placeAt(path));
  notify('files', path.slice(path.lastIndexOf('/') + 1), 'It is not there any more.');
}

/** Shows an item in its folder. */
function reveal(ref) {
  goTo(placeOf(ref));
  select([ref]);
  $(`[data-window="files"] [data-ref="${ref}"]`)?.scrollIntoView({ block: 'nearest' });
}

async function showPath(path) {
  const ref = await findByPath(path);
  if (ref) reveal(ref);
  else notify('files', path.slice(path.lastIndexOf('/') + 1), 'It is not there any more.');
}

/** Opens everything that is chosen. Folders come in tabs, so that all of them are there. */
function open(ref) {
  const refs = targets(ref);
  if (refs.length < 2) return openItem(ref);
  if (refs.length > MOST) return notify('files', nameOf(refs), `Open up to ${MOST} at a time.`);
  for (const one of refs) {
    const item = findItem(one);
    if (item?.kind === 'folder' && placeOf(one) !== 'trash')
      newTab('files', { current: item.target });
    else openItem(one);
  }
}

/* ---------- Selection ---------- */

function choose(chosen) {
  const { refs } = (state.chosen = chosen);
  const live = ['columns', 'gallery'].includes(prefs.filesView);
  if (live && refs.length && placeOf(refs[0]) === state.current && $('[data-window="files"]'))
    renderWindow('files');
  const names = new Set(refs);
  $$('[data-ref]').forEach((node) =>
    node.classList.toggle('selected', names.has(node.dataset.ref)),
  );
  showStatus();
}

/** Chooses exactly these items. */
export const select = (refs) =>
  choose(refs.length ? { refs, lead: refs.at(-1), anchor: refs[0] } : nothing);

const orderOf = (place) => folders[place].items.map((item) => refOf(place, item));

/** One click selects and two open. A finger opens with one tap. */
function pick(ref) {
  if (state.renaming === ref) return;
  if (held.add || held.range) {
    lastPick = { ref: null, time: 0 };
    return choose(click(state.chosen, ref, held, orderOf(placeOf(ref))));
  }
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
  choose(only(ref));
}

function stepSelection(key, range) {
  const nodes = $$(`[data-ref^="${placeOf(lead())}/"]`).filter((node) => node.offsetParent);
  const index = nodes.findIndex((node) => node.dataset.ref === lead());
  if (index < 0) return;
  const top = nodes[0].offsetTop;
  const inRow = nodes.filter((node) => node.offsetTop === top).length;
  const move = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -inRow, ArrowDown: inRow }[key];
  const next = nodes[index + move];
  if (!next) return;
  const { ref } = next.dataset;
  choose(click(state.chosen, ref, { range }, orderOf(placeOf(ref))));
  $(`[data-ref="${ref}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

/** Whether the window shows this folder. Columns also show the folders around the open one. */
function isShown(place) {
  if (place === state.current) return true;
  if (prefs.filesView !== 'columns') return false;
  let above = parentOf(state.current);
  while (above && above !== place) above = parentOf(above);
  return Boolean(above);
}

/** Keys and menus only act on what can be seen in front, never on files that went elsewhere. */
function leadInFront() {
  if (!lead() || !findItem(lead())) return null;
  const place = placeOf(lead());
  const inFront = getActive();
  const isSeen = inFront ? inFront === 'files' && isShown(place) : place === 'desktop';
  return isSeen ? lead() : null;
}

/** The folder that the keys act on: the open one, the desktop, or null. */
function placeInFront() {
  if (layerIsOpen()) return null;
  const inFront = getActive();
  if (!inFront) return 'desktop';
  if (inFront !== 'files') return null;
  return leadInFront() ? placeOf(lead()) : state.current;
}

function selectAll() {
  const place = placeInFront();
  if (place) select(orderOf(place));
  return Boolean(place);
}

/* ---------- Changes ---------- */

function changed(chosen) {
  state.chosen = keepOnly(chosen, findItem);
  if ($('[data-window="files"]')) renderWindow('files');
  onChange();
}

/** Items that cannot be changed: folders of the system, the Trash, and disks for reading. */
const isFixed = (ref, item = findItem(ref)) =>
  !item || isProtected(item) || placeOf(ref) === 'trash' || Boolean(diskOf(placeOf(ref))?.readOnly);

/** What is in the dock stays there when it gets another name or folder. */
function follow(steps) {
  for (const { kind, from, to } of steps) {
    if (kind !== 'moved') continue;
    const at = to.lastIndexOf('/');
    const place = placeAt(to.slice(0, Math.max(at, 0)));
    const item = folders[place]?.items.find(({ name }) => name === to.slice(at + 1));
    if (item) followFile(from, refOf(place, item));
  }
}

/** Reads what a batch changed. `undo` is what the menu calls it. */
async function finish(batch, undo) {
  const made = await finishBatch(batch);
  follow(batch.steps);
  const count = batch.steps.length;
  if (undo) remember(batch.title ?? (count > 1 ? `${undo} of ${count} Items` : undo), batch.steps);
  return made;
}

/** Does a change and selects the result. When it fails, the reason is shown. */
async function change(work, title, undo = '') {
  const batch = newBatch();
  let ref = null;
  try {
    ref = (await work(batch)) ?? null;
  } catch (error) {
    notify('files', title, error.message);
  }
  ref = (await finish(batch, undo)).at(-1) ?? ref;
  changed(only(ref));
  return ref;
}

/**
 * Does the same with several items, one after the other, and selects what is new. What does not
 * work is told at the end and does not stop the others. `name` says what happens meanwhile, and
 * `undo` is the name of the change in the menu.
 */
async function changeAll(refs, work, name = '', undo = '') {
  const batch = newBatch();
  const title = nameOf(refs);
  const problems = [];
  let done = 0;
  for (const ref of refs) {
    if (name) {
      working = `${name}${refs.length > 1 ? ` ${++done} of ${refs.length}` : ''}…`;
      showStatus();
    }
    const item = findItem(ref);
    try {
      if (item) await work(ref, batch);
    } catch ({ message }) {
      problems.push(refs.length > 1 ? `“${item.name}”: ${message}` : message);
    }
  }
  working = '';
  const made = await finish(batch, undo);
  const more = problems.length > 1 ? ` (and ${problems.length - 1} more)` : '';
  if (problems.length) notify('files', title, problems[0] + more);
  changed(made.length ? { refs: made, lead: made.at(-1), anchor: made[0] } : nothing);
  return made;
}

/** Takes the last change back, or does it again. */
async function takeBack(again) {
  const batch = newBatch();
  const done = await goBack(again, (step) => reverse(step, batch));
  if (!done) return;
  const made = await finishBatch(batch);
  follow(done.steps);
  refreshFacts();
  if (done.problem) notify('files', `${again ? 'Redo' : 'Undo'} ${done.name}`, done.problem);
  changed(made.length ? { refs: made, lead: made.at(-1), anchor: made[0] } : state.chosen);
}

const undoNames = { move: 'Move', copy: 'Copy', duplicate: 'Duplicate' };
/** Moves or copies items into a folder, or makes aliases of them there. */
async function put(refs, place, kind) {
  if (kind === 'alias')
    return changeAll(refs, (ref, batch) => makeAlias(ref, place, batch), '', 'Alias');
  const batch = newBatch();
  const title = nameOf(refs);
  const { chosen } = state;
  let done = null;
  try {
    done = await carry(kind, refs, place, batch);
  } catch ({ message }) {
    notify('files', title, message);
  }
  const made = await finish(batch, undoNames[kind]);
  const [first, ...others] = done?.problems ?? [];
  if (first) {
    const more = others.length ? ` (and ${others.length} more)` : '';
    notify('files', title, `“${first.name}”: ${first.text}${more}`);
  }
  // Whoever went on to something else in the meantime keeps what is chosen now.
  if (made.length && state.chosen.lead === chosen.lead && !state.renaming)
    changed({ refs: made, lead: made.at(-1), anchor: made[0] });
  else if (!state.renaming) changed(state.chosen);
  return made;
}

/** What was dragged to a folder. On the desktop it lies where it was dropped. */
async function drop(refs, place, kind, point) {
  if (place === 'trash') return throwAway(refs);
  const made = await put(refs, place, kind);
  if (point && place === 'desktop' && made.length) placeOnDesktop(made, point);
}

/** Keeps items for Paste. Other apps can take them too. */
function carryAlong(refs, cut) {
  clipboard = { refs, cut };
  shareFiles(refs);
}

/** What was copied last goes into the folder: files from here, or something from another app. */
async function paste(target) {
  const place = target || state.current;
  if (!canPaste(place)) return;
  const others = await fromOthers();
  if (others?.refs.length) return put(others.refs, place, 'copy');
  if (others)
    return others.kind === 'files'
      ? notify('files', 'Paste', 'The copied files are outside of your folders.')
      : change((batch) => pasteAsFile(place, batch), 'Paste', 'Paste');
  if (!clipboard?.refs.some(findItem))
    return notify('files', 'Paste', 'Nothing was copied yet that can be pasted here.');
  const { refs, cut } = clipboard;
  if (cut) clipboard = null;
  return put(refs, place, cut ? 'move' : 'copy');
}

async function throwAway(refs) {
  const left = [];
  const throwOne = async (ref, batch) => {
    if ((await trashItem(ref, batch)) === false) left.push(ref);
  };
  await changeAll(refs, throwOne, '', 'Move to Trash');
  // What is in the Trash now is not selected there.
  changed(nothing);
  if (left.length) askErase(left, 'This disk has no Trash.');
}

function erase() {
  closeLayer();
  return changeAll(doomed.splice(0), eraseItem);
}

/** The first click gives all items the tag, and the next one takes it away again. */
function tagAll(refs, tag) {
  const have = (ref) => findItem(ref)?.tag === tag;
  const all = refs.every(have);
  const { chosen } = state;
  return changeAll(
    refs.filter((ref) => have(ref) === all),
    (ref, batch) => setTag(ref, tag, batch),
    '',
    'Tag',
  ).then(() => changed(chosen));
}

/** On the real system something from another app can wait, which only the computer knows. */
const canPaste = (place) => !isClosed(place) && Boolean(system || clipboard?.refs.some(findItem));
export const canPasteOnDesktop = () => canPaste('desktop');

/** Whether an item takes another name. An app only gets it on this computer. */
const canRename = (ref, item = findItem(ref)) => item?.kind === 'app' || !isFixed(ref, item);

/** A folder of the system says why it keeps its name. Many items get their names in a dialog. */
function rename(ref) {
  const refs = targets(ref);
  const item = findItem(ref);
  if (!item) return;
  if (refs.length > 1) return renameMany(refs);
  if (item.kind === 'folder' && isProtected(item))
    return explainFixed(ref, (one) => runAction('files:alias', one));
  startRename(ref);
}

async function renameMany(refs) {
  if (refs.some((ref) => isFixed(ref))) return;
  const steps = await askNames(refs);
  if (!steps) return;
  const { chosen } = state;
  await change((batch) => renameAll(steps, batch), nameOf(refs), 'Rename');
  changed(chosen);
}

function startRename(ref) {
  const item = findItem(ref);
  if (!canRename(ref, item)) return;
  state.renaming = ref;
  changed(only(ref));
  const input = $('.rename');
  if (!input) return void (state.renaming = null);
  input.focus();
  const title = titleOf(item);
  const dot = item.kind === 'folder' ? -1 : title.lastIndexOf('.');
  input.setSelectionRange(
    0,
    dot > 0 && !['app', 'launcher'].includes(item.kind) ? dot : title.length,
  );
}

function endRename(save) {
  const ref = state.renaming;
  if (!ref) return;
  const value = $('.rename')?.value ?? '';
  const item = findItem(ref);
  state.renaming = null;
  changed(only(ref));
  if (!save || !item || !value.trim() || value.trim() === titleOf(item)) return;
  if (item.kind === 'app') return nameApp(item.target, value);
  // The end of the name says what a launcher is, and nobody sees it.
  return giveName(ref, titleOf(item) === item.name ? value : `${value.trim()}${LAUNCHER}`);
}

/** Tab goes on with the next item, as people know it from Windows. */
async function renameNext(way) {
  const ref = state.renaming;
  const order = orderOf(placeOf(ref));
  const next = order[order.indexOf(ref) + way];
  await endRename(true);
  if (next && canRename(next)) startRename(next);
}

async function giveName(ref, name) {
  const item = findItem(ref);
  const wanted = await askEnd(item, name.trim());
  if (!wanted || wanted === item.name) return;
  if (wanted.startsWith('.') && !item.name.startsWith('.'))
    return notify('files', item.name, 'A name cannot begin with a dot.');
  if (isTaken(ref, wanted)) return askOther(titleOf({ ...item, name: wanted }));
  await change((batch) => renameItem(ref, wanted, batch), item.name, 'Rename');
  changed(only(ref));
}

const askEmpty = () =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Empty Trash"><h2>Delete the items in the Trash forever?</h2><p>You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('files:empty')}>Empty Trash</button></div></div>`,
    { dim: true },
  );

/** Nothing is deleted for good without this question. `why` says why it is not in the Trash. */
function askErase(refs, why = '') {
  doomed = refs;
  const what = refs.length > 1 ? nameOf(refs) : `“${esc(nameOf(refs))}”`;
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Delete forever"><h2>Delete ${what} forever?</h2><p>${why} You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('files:erase')}>Delete</button></div></div>`,
    { dim: true },
  );
}

async function newFolderIn(place) {
  const ref = await change((batch) => createFolder(place, batch), 'New Folder', 'New Folder');
  if (ref) startRename(ref);
}

/* ---------- Menus and keys ---------- */

function fileMenu(ref) {
  const item = findItem(ref);
  if (!item) return null;
  if (!state.chosen.refs.includes(ref)) choose(only(ref));
  const refs = targets(ref);
  const one = refs.length === 1;
  if (placeOf(ref) === 'trash')
    return (
      menuItem('Put Back', 'files:put-back', ref) +
      line +
      menuItem('Get Info', 'files:info', ref, { icon: 'info' }) +
      menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
      line +
      menuItem('Delete Forever…', 'files:erase-ask', ref, { icon: 'trash' }) +
      menuItem('Empty Trash…', 'files:empty-ask')
    );
  const fixed = refs.some((each) => isFixed(each));
  return (
    menuItem('Open', 'files:open', ref) +
    (one && item.kind === 'folder'
      ? menuItem('Open in New Tab', 'files:open-tab', item.target)
      : '') +
    (one ? openWithMenu(ref) : '') +
    line +
    renameRow(ref, refs) +
    iconRow(ref, refs) +
    menuItem('Get Info', 'files:info', ref, { icon: 'info' }) +
    vaultItems(refs) +
    (one && item.kind === 'folder' && !item.alias ? hideFolderItem(item) : '') +
    menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
    pastItem(item, one) +
    line +
    menuItem('Cut', 'files:cut', ref, { keys: '⌘X', disabled: fixed }) +
    menuItem('Copy', 'files:copy', ref, { keys: '⌘C', disabled: item.kind === 'app' }) +
    (one && item.kind === 'folder'
      ? menuItem('Paste into Folder', 'files:paste', item.target, {
          disabled: !canPaste(item.target),
        })
      : '') +
    menuItem('Duplicate', 'files:duplicate', ref, { keys: '⌘D', disabled: fixed }) +
    moreRows(ref, refs, fixed) +
    line +
    gatherRow(ref, refs, fixed) +
    archiveItems(refs) +
    quickMenu(ref, refs, { fixed, closed: isClosed(placeOf(ref)) }) +
    sendMenu(refs.map((each) => findItem(each)?.path).filter(Boolean), mailRow(refs)) +
    (one && item.path && item.kind === 'picture'
      ? menuItem('Set as Wallpaper', 'photos:wallpaper', item.path)
      : '') +
    (one && item.kind === 'folder' && item.target ? terminalRow(item.target) : '') +
    aliasItems(ref, refs, { isFixed: isClosed(placeOf(ref)) }) +
    line +
    menuItem('Move to Trash', 'files:trash', ref, {
      keys: '⌘⌫',
      icon: 'trash',
      disabled: fixed,
    }) +
    (item.kind === 'app' ? '' : line + tagRow(ref))
  );
}

/** The key that people know from their other computer. Both of them work. */
const renameKeys = () => (prefs.keyStyle === 'windows' ? 'F2' : '↩');

/** Folders of the system have this row too, and it says why they keep their name. */
function renameRow(ref, refs, keys = renameKeys()) {
  const one = refs.length === 1;
  const isShut = placeOf(refs[0]) === 'trash' || diskOf(placeOf(refs[0]))?.readOnly;
  const can = one ? !isShut : !refs.some((each) => isFixed(each));
  const label = one ? 'Rename' : `Rename ${refs.length} Items…`;
  return menuItem(label, 'files:rename', ref, { keys, icon: 'pen', disabled: !can });
}

const tagRow = (ref) =>
  `<div class="tags">${Object.entries(tags)
    .map(
      ([id, [name, color]]) =>
        `<button ${on('files:tag', `${ref}=${id}`)} aria-label="${name}" aria-pressed="${targets(ref).every((one) => findItem(one)?.tag === id)}" style="--color:${color}"></button>`,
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
  menuItem('New Folder', 'files:new', '', { disabled: isClosed(state.current) }) +
  newFileMenu('', isClosed(state.current)) +
  menuItem('Paste', 'files:paste', '', { keys: '⌘V', disabled: !canPaste(state.current) }) +
  terminalRow(state.current) +
  placeRow(state.current) +
  line +
  viewItems();

/** The place under the pointer in the sidebar. */
const sidebarMenu = (place) =>
  diskOf(place)
    ? diskMenu(diskOf(place).id)
    : menuItem('Open', 'files:go', place) + menuItem('Open in New Tab', 'files:open-tab', place);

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
    ['music', ''],
    ['videos', ''],
    ['applications', '⇧⌘A'],
    ['trash', ''],
  ]
    .filter(([id]) => folders[id])
    .map(([id, keys]) => menuItem(folders[id].name, 'files:go', id, { icon: markOf(id), keys }))
    .join('') +
  line +
  (terminalRow(state.current) ||
    menuItem('Terminal', 'window:open', 'terminal', { icon: 'terminal' }));

/** The menu bar while Files is in front. Its rows act on what is selected. */
function menus() {
  const ref = leadInFront();
  const item = findItem(ref);
  const none = !item;
  const many = targets(ref).length > 1;
  const fixed = none || targets(ref).some((one) => isFixed(one));
  const closed = isClosed(state.current);
  return {
    app: menuItem('Empty Trash…', 'files:empty-ask', '', {
      keys: '⇧⌘⌫',
      icon: 'trash',
      disabled: !folders.trash.items.length,
    }),
    File:
      menuItem('New Files Window', 'files:window', '', { keys: '⌘N' }) +
      menuItem('New Folder', 'files:new', '', { keys: '⇧⌘N', disabled: closed }) +
      newFileMenu('', closed) +
      menuItem('New Tab', 'tabs:new', 'files', { keys: '⌘T' }) +
      menuItem('Open', 'files:open', ref ?? '', { keys: '⌘↓', disabled: none }) +
      line +
      menuItem('Get Info', 'files:info', ref ?? '', {
        keys: '⌘I',
        icon: 'info',
        disabled: none,
      }) +
      (none
        ? menuItem('Rename', 'files:rename', '', { icon: 'pen', disabled: true })
        : renameRow(ref, targets(ref), '') + iconRow(ref, targets(ref))) +
      menuItem('Duplicate', 'files:duplicate', ref ?? '', {
        keys: '⌘D',
        disabled: fixed,
      }) +
      (none ? '' : archiveItems(targets(ref)) + pastItem(item, !many) + vaultItems(targets(ref))) +
      placeRow(state.current) +
      menuItem('Quick Look', 'files:look', ref ?? '', {
        keys: '⌘Y',
        icon: 'eye',
        disabled: none,
      }) +
      menuItem('Make Alias', 'files:alias', ref ?? '', { keys: '⌃⌘A', disabled: fixed }) +
      menuItem('Show Original', 'files:original', ref ?? '', {
        keys: '⌘R',
        disabled: none || many || !(item.original || item.kind === 'launcher'),
      }) +
      line +
      menuItem('Move to Trash', 'files:trash', ref ?? '', {
        keys: '⌘⌫',
        icon: 'trash',
        disabled: fixed,
      }) +
      menuItem('Delete Forever…', 'files:erase-ask', ref ?? '', {
        keys: '⌥⌘⌫',
        disabled: none || (fixed && placeOf(ref) !== 'trash'),
      }),
    // While nobody types, ⌘Z belongs to the files.
    undo: menuItem(`Undo ${nextUndo() ?? ''}`.trim(), 'files:undo', '', {
      keys: '⌘Z',
      disabled: !nextUndo(),
    }),
    redo: menuItem(`Redo ${nextRedo() ?? ''}`.trim(), 'files:redo', '', {
      keys: '⇧⌘Z',
      disabled: !nextRedo(),
    }),
    // The rows above these belong to text. The same keys work for a selected file, see onKey.
    Edit:
      menuItem('Cut Item', 'files:cut', ref ?? '', { disabled: fixed }) +
      menuItem('Copy Item', 'files:copy', ref ?? '', {
        disabled: none || item.kind === 'app' || placeOf(ref) === 'trash',
      }) +
      menuItem('Paste Item', 'files:paste', '', { disabled: !canPaste(state.current) }) +
      menuItem('Copy Path of Item', 'files:copy-path', ref ?? '', {
        keys: '⌥⌘C',
        disabled: none || item.kind === 'app' || placeOf(ref) === 'trash',
      }) +
      line +
      menuItem('Find…', 'search', '', { keys: '⌘F' }),
    View: viewItems(),
    afterView: { Go: goItems() },
  };
}

const isText = (node) => Boolean(node?.closest?.('input, textarea, [contenteditable]'));

const clipboardKeys = { A: 'select-all', C: 'copy', X: 'cut', V: 'paste' };

/** ⌘A, ⌘C, ⌘X and ⌘V, or with Ctrl, act on files when no text field has the focus. */
function clipboardKey(event) {
  const keys = keysOf(event);
  const key = Object.keys(clipboardKeys).find((one) =>
    keysFor(clipboardKeys[one]).some((its) => [its, its.replace('⌘', '⌃')].includes(keys)),
  );
  const inFiles = getActive() === 'files';
  if (!key || layerIsOpen() || (getActive() && !inFiles)) return false;
  if (isText(event.target)) return false;
  if (key === 'A') return selectAll();
  const place = inFiles ? state.current : 'desktop';
  if (key === 'V') return canPaste(place) && (paste(place), true);
  const refs = targets(leadInFront());
  const items = refs.map(findItem);
  if (!refs.length || items.some((item) => !item || item.kind === 'app')) return false;
  if (placeOf(refs[0]) === 'trash') return false;
  if (key === 'X' && refs.some((ref) => isFixed(ref))) return false;
  carryAlong(refs, key === 'X');
  return true;
}

/** Keys that Explorer has, besides those that the menus show. */
const explorerKeys = { '⌥↩': 'files:info', '⌃⇧C': 'files:copy-path', '⇧⌦': 'files:erase-ask' };

function onKey(event) {
  if (state.renaming) {
    if (event.key === 'Enter') endRename(true);
    else if (event.key === 'Tab') renameNext(event.shiftKey ? -1 : 1);
    else if (event.key === 'Escape') endRename(false);
    else return;
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  if (quickLookIsOpen()) {
    const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    if (step) stepQuickLook(step, state.chosen.refs);
    else if (event.key === ' ' || event.key === 'Escape') closeQuickLook();
    else return;
    event.preventDefault();
    return;
  }
  if (clipboardKey(event)) return (event.preventDefault(), event.stopPropagation());
  // Whoever knows Windows takes something back with Ctrl+Z, and does it again with Ctrl+Y.
  if (keysOf(event) === '⌃Y' && prefs.keyStyle === 'windows' && placeInFront()) {
    if (isText(event.target)) return;
    event.preventDefault();
    return takeBack(true);
  }
  const ref = leadInFront();
  if (!ref || layerIsOpen()) return;
  if (isText(event.target)) return;
  const known = explorerKeys[exactKeysOf(event)];
  if (known) {
    runAction(known, ref);
    event.stopPropagation();
    return event.preventDefault();
  }
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === ' ') openQuickLook(ref);
  else if (['Enter', 'F2'].includes(event.key)) rename(ref);
  else if (event.key === 'Delete')
    runAction(placeOf(ref) === 'trash' ? 'files:erase-ask' : 'files:trash', ref);
  else if (event.key.startsWith('Arrow')) stepSelection(event.key, event.shiftKey);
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
    .filter((id) => !isAppHidden(id))
    .map((id) => ({
      id,
      kind: 'app',
      target: id,
      name: plainName(id),
      size: '--',
      created: STARTED,
    }))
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
      ready: () => refreshShown(),
    });
    registerActions({
      'files:go': goTo,
      'files:back': () => step(state.back, state.forward),
      'files:forward': () => step(state.forward, state.back),
      'files:up': goUp,
      'files:pick': pick,
      'files:open': open,
      'files:open-one': openItem,
      'files:open-path': openPath,
      'files:show-path': showPath,
      'files:cut': (ref) => carryAlong(targets(ref), true),
      'files:copy': (ref) => carryAlong(targets(ref), false),
      'files:paste': paste,
      'files:open-tab': (place) => newTab('files', { current: place }),
      // One window holds everything, so another window is another tab in it.
      'files:window': () => (windows.has('files') ? newTab('files') : openWindow('files')),
      'files:view': (view) => setPref('filesView', view),
      'files:look': (ref) => (quickLookIsOpen() ? closeQuickLook() : openQuickLook(ref)),
      'files:new': (place) => {
        if (place === 'desktop') return newFolderIn('desktop');
        openWindow('files');
        newFolderIn(isClosed(state.current) ? 'home' : state.current);
      },
      'files:rename': rename,
      'files:undo': () => takeBack(false),
      'files:redo': () => takeBack(true),
      'files:duplicate': (ref) => put(targets(ref), placeOf(ref), 'duplicate'),
      'files:info': (ref) => runAction('info:show', targets(ref).join(' ')),
      'files:trash': (ref) => throwAway(targets(ref)),
      'files:erase': erase,
      'files:erase-ask': (ref) => {
        const refs = targets(ref).filter((one) => placeOf(one) === 'trash' || !isFixed(one));
        if (refs.length) askErase(refs);
      },
      'files:put-back': (ref) =>
        changeAll(targets(ref), putBack, '', 'Put Back').then(() => changed(nothing)),
      'files:tag': (pair) => {
        const [ref, tag] = pair.split('=');
        tagAll(targets(ref), tag);
      },
      'files:empty-ask': askEmpty,
      'files:empty': () => (closeLayer(), change(() => emptyTrash(), 'Trash')),
    });
    onFoldersChange(() => {
      // A new drawing would put the old name back while a new one is typed.
      if (!state.renaming) changed(state.chosen);
    });
    // Other apps change files too, so the lists are read again when the shell gets the focus.
    const readAgain = () => refreshShown('home', 'desktop', 'downloads', 'trash');
    readAgain();
    addEventListener('focus', readAgain);
    onQuickLookMove((ref) =>
      choose(state.chosen.refs.includes(ref) ? { ...state.chosen, lead: ref } : only(ref)),
    );
    /** Shows nothing of a disk or of a folder any more. `to` is where the window goes. */
    const leave = (path, to = 'home') => {
      const isOnIt = (place) => `${folders[place]?.path}/`.startsWith(`${path}/`);
      if (isOnIt(placeOf(lead() ?? '')) && quickLookIsOpen()) closeQuickLook();
      // A film in the preview of a column would keep the disk busy.
      if (isOnIt(state.current)) Object.assign(state, { current: to, chosen: nothing });
      runAction('info:leave', path);
      runAction('photos:leave', path);
      runAction('music:leave', path);
    };
    initDisks({ changed: () => changed(state.chosen), leave });
    initHiding(openFolder);
    initVaults({
      changed: () => state.renaming || changed(state.chosen),
      leave(path) {
        leave(path, placeAt(path) ?? 'home');
        forgetBelow(path);
        changed(state.chosen);
      },
    });
    initArchiveMenu({ targets, select });
    initRename();
    initCopies();
    initMore({ targets, put, place: () => state.current });
    initFileRows({ canRename, giveName });
    initQuick({ targets, change, changeAll });
    initNewFiles({ change, targets, select, startRename, place: () => state.current });
    const { takePicture } = initIcons({
      targets,
      changeAll,
      after: (refs) => () => select(refs.filter(findItem)),
    });
    initFacts({
      redraw: () => renderWindow('info'),
      async change(work, title, undo) {
        const { chosen } = state;
        await change(work, title, undo);
        changed(chosen);
      },
    });
    initSlowClick({ isAlone: (ref) => targets(ref).length === 1 && leadInFront() === ref, rename });
    initFileDrag({
      current: () => state.current,
      together: targets,
      drop,
      keep: announceFiles,
      dress: takePicture,
    });
    ({ addApp } = initAliases({
      targets,
      change,
      changeAll,
      reveal,
      place: (refs, point) => placeOnDesktop(refs, point),
    }));
    addContextMenu('[data-ref]', (element) => fileMenu(element.dataset.ref));
    addContextMenu('[data-window="files"] .sidebar [data-action="files:go"]', (element) =>
      sidebarMenu(element.dataset.value),
    );
    addContextMenu('[data-window="files"] .sidebar [data-action="disks:open"]', ({ dataset }) =>
      diskMenu(dataset.value),
    );
    addContextMenu('#desktop-icons > [data-action="files:go"]', ({ dataset }) =>
      dataset.disk ? diskMenu(dataset.disk) : sidebarMenu(dataset.value),
    );
    addContextMenu('#desktop-icons [data-disk]', ({ dataset }) => diskMenu(dataset.disk));
    addContextMenu('[data-window="files"] .body', placeMenu);
    // Before the shell's own keys, so that Escape first closes what is on top.
    document.addEventListener('keydown', onKey, true);
    document.addEventListener(
      'click',
      ({ ctrlKey, metaKey, altKey, shiftKey }) =>
        (held = { add: ctrlKey || metaKey || altKey, range: shiftKey }),
      true,
    );
    // The menu bar asks the app in front before it selects text.
    document.addEventListener('edit', (event) => {
      if (event.detail === 'selectAll' && !isText(event.target) && selectAll())
        event.preventDefault();
    });
    document.addEventListener('pointerdown', (event) => {
      const { target, ctrlKey, metaKey, altKey, shiftKey } = event;
      if (state.renaming && !target.closest('.rename')) endRename(true);
      const body = target.closest('[data-window="files"] .body');
      if (!body || target.closest('[data-ref]')) return;
      const before = ctrlKey || metaKey || altKey || shiftKey ? state.chosen.refs : [];
      if (!before.length) select([]);
      // In columns and in the gallery there is no room for a box. A finger scrolls the list.
      const hasRoom = ['icons', 'list'].includes(prefs.filesView);
      const onBar = event.offsetX > target.clientWidth && target === body;
      if (event.button !== 0 || event.pointerType === 'touch' || !hasRoom || onBar) return;
      dragBox(event, body, { choose: (refs) => select([...new Set([...before, ...refs])]) });
    });
  },
};
