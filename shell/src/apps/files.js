import { registerActions, runAction } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { keysOf, signOf } from '../core/keys.js';
import { patch } from '../core/patch.js';
import { prefs, setPref } from '../core/prefs.js';
import { keysFor } from '../core/shortcuts.js';
import { appName } from '../data/apps.js';
import {
  copyItem,
  createFolder,
  diskOf,
  duplicateItem,
  emptyTrash,
  eraseItem,
  findItem,
  findByPath,
  finishBatch,
  folders,
  holderOf,
  isProtected,
  LAUNCHER,
  listApplications,
  makeAlias,
  moveItem,
  newBatch,
  onFoldersChange,
  parentOf,
  pathOf,
  placeAt,
  placeOf,
  putBack,
  refOf,
  refreshFolders,
  renameItem,
  setTag,
  tags,
  titleOf,
  trashItem,
} from '../data/folders.js';
import { formatBytes } from '../data/home-files.js';
import { forgetHistory, loadHistory, noteOpened } from '../data/file-history.js';
import { fold } from '../data/searches.js';
import { click, keepOnly, nothing, only } from '../data/selection.js';
import { entryOf, nameOfEntry, placeOfEntry } from '../data/sidebar-places.js';
import { systemApps } from '../data/system-apps.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item as menuItem, line, submenu } from '../shell/menu.js';
import { newTab, tabStates, useTabs } from '../shell/tabs.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, layerIsOpen, openLayer } from '../shell/overlays.js';
import { getActive, onWindowsChange, openWindow, renderWindow, windows } from '../shell/windows.js';
import { archiveItems, initArchiveMenu } from './archive-menu.js';
import { aliasItems, announceFiles, followFile, initAliases, openStandIn } from './file-alias.js';
import { initArrange, viewButtons, viewItems } from './file-arrange.js';
import { dragBox } from './file-box.js';
import { diskMenu, initDisks } from './file-disks.js';
import { initFileDrag } from './file-drag.js';
import { drawBody, drawFooter, drawPath } from './file-layout.js';
import { afterDrawing, initPlaces } from './file-places.js';
import {
  enterSearch,
  initSearch,
  searchBar,
  searchField,
  searchStatus,
  sweepSearches,
} from './file-search.js';
import { lookFor } from './file-looks.js';
import { initGoTo } from './file-path.js';
import { drawSidebar, initSidebar, isInSidebar } from './file-sidebar.js';
import { canUnfold, initViews, neighbour, orderOf, placesOf } from './file-views.js';
import { openFile, openWithMenu } from './open-with.js';
import { enterNetwork, initServers } from './servers.js';
import { sendMenu } from './phone-share.js';
import { markOf, smallPicture, tagDot } from './previews.js';
import {
  closeQuickLook,
  onQuickLookMove,
  openQuickLook,
  quickLookIsOpen,
  quickLookKey,
} from './quick-look.js';
import { toolGroup } from './ui.js';

/** So many items are opened at once. */
const MOST = 10;

const fresh = () => ({
  current: 'home',
  back: [],
  forward: [],
  chosen: nothing,
  renaming: null,
  /** Folders whose content the list shows below them. */
  open: new Set(),
  /** The other pane: the same five values. `side` is 1 while the right one is in front. */
  other: null,
  side: 0,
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

/** What the views need to know of a pane. */
const paneOf = ({ current, chosen, open: unfolded }, more) => ({
  place: stay(current),
  look: lookFor(stay(current)),
  chosen,
  open: unfolded,
  ...more,
});
/** The look of the open folder. */
const here = () => lookFor(stay(state.current));

/** These places are made by the system, so nothing can be added to them. */
const closedPlaces = ['trash', 'applications'];
const isClosed = (place) =>
  !folders[place] ||
  folders[place].virtual ||
  closedPlaces.includes(place) ||
  Boolean(diskOf(place)?.readOnly);
/** A disk can be gone from one moment to the next, and what was shown of it with it. */
const stay = (place) => (folders[place] ? place : 'home');

/* ---------- Drawing ---------- */

/** The pane that is drawn now, when it is not the one in front. */
let behind = null;

/**
 * One file. The desktop and every view of the Files app use the same button. With a `start`, that
 * and the name are one cell, and `extra` are the other ones.
 */
export function fileButton(place, item, extra = '', start = '') {
  const ref = refOf(place, item);
  const { refs } = (behind ?? state).chosen;
  const isRenaming = state.renaming === ref && !behind;
  const name = isRenaming
    ? `<input class="rename" value="${esc(titleOf(item))}" aria-label="New name" autocomplete="off" spellcheck="false">`
    : `<span>${tagDot(item)}${esc(titleOf(item))}</span>`;
  // A field inside a button cannot take a space, so a file that is being renamed is a plain box.
  const tag = isRenaming ? 'div' : 'button';
  const first = `${start}${smallPicture(item)}${name}`;
  return `<${tag} class="file ${refs.includes(ref) ? 'selected' : ''} ${item.hidden ? 'is-hidden' : ''}" data-ref="${ref}" ${on('files:pick', ref)}>${start ? `<span class="name-cell">${first}</span>` : first}${extra}</${tag}>`;
}

function statusText() {
  if (working) return working;
  const { items, hidden = [], status } = folders[state.current];
  if (status) return status();
  const total =
    here().view === 'list' && state.open.size
      ? orderOf(paneOf(state)).length
      : items.length + (prefs.filesHidden ? hidden.length : 0);
  const chosen = state.chosen.refs.filter((ref) => isShown(placeOf(ref))).map(findItem);
  if (chosen.length) {
    // The size of a folder is not known without a walk through all of it.
    const isKnown = chosen.every((item) => item?.bytes !== undefined);
    const size = isKnown
      ? `, ${formatBytes(chosen.reduce((sum, { bytes }) => sum + bytes, 0))}`
      : '';
    return `${chosen.length} of ${Math.max(total, chosen.length)} selected${size}`;
  }
  if (searchStatus(state.current)) return searchStatus(state.current);
  const fixed = diskOf(state.current)?.readOnly ? ', can only be read' : '';
  return `${total} item${total === 1 ? '' : 's'}${fixed}`;
}

/** What the path bar names: the chosen file, and the folder that it is in. */
function endOfPath() {
  const ref = state.chosen.refs.length === 1 && lead();
  if (!ref || !isShown(placeOf(ref))) return [state.current, null];
  return [placeOf(ref), placeOf(ref) === 'trash' ? null : findItem(ref)];
}

function showStatus() {
  const node = $('[data-window="files"] .status');
  if (node) node.textContent = statusText();
  const path = $('[data-window="files"] .path-bar');
  if (path) patch(path, drawPath(...endOfPath()));
}

/** The files of the pane in front, and of the other one, from left to right. */
function drawPanes() {
  const front = paneOf(state, { top: searchBar(state.current) });
  const chosen = state.chosen.refs.map(findItem).filter(Boolean);
  if (!state.other) return drawBody([front], 0, chosen);
  const other = paneOf(state.other);
  return drawBody(state.side ? [other, front] : [front, other], state.side, chosen);
}

function render() {
  state.current = stay(state.current);
  if (state.other) state.other.current = stay(state.other.current);
  const { current } = state;
  const { name, items } = folders[current];
  const look = here();
  const inTrash = current === 'trash';
  const search = searchField(current);
  return {
    className: `files ${state.other || prefs.filesPreview ? 'split' : ''}`,
    title: esc(name),
    page: state.other ? 'two' : `${current} ${look.view}`,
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
      (folders[current].draw ? '' : viewButtons(look)) +
      (inTrash
        ? `<button class="text-button" ${on('files:empty-ask')} ${items.length ? '' : 'disabled'}>Empty</button>`
        : folders[current].virtual
          ? ''
          : toolGroup([
              {
                action: 'files:new',
                label: 'New Folder',
                icon: 'newFolder',
                disabled: isClosed(current),
              },
            ])) +
      search,
    sidebar: prefs.filesSidebar ? drawSidebar(current) : '',
    body: drawPanes(),
    footer: drawFooter({
      place: current,
      end: endOfPath(),
      text: statusText(),
      look,
    }),
    ready: afterDrawing,
  };
}

/* ---------- Moving around ---------- */

/** Reads the folder in front again, and with it the folders that the columns show. */
function refreshShown(...more) {
  const shown = [...more, ...placesOf(paneOf(state))];
  if (state.other) shown.push(...placesOf(paneOf(state.other)));
  for (let place = state.current; place; place = parentOf(place)) shown.push(place);
  return refreshFolders(...shown);
}

const draw = () => renderWindow('files');

/** What happens when a place opens, besides reading it. */
function entered(id) {
  enterSearch(id);
  if (id === 'network') enterNetwork();
  if (id === 'recents') loadHistory(true).then(() => refreshFolders('recents'));
  rememberFolder(id);
}

function goTo(id) {
  if (!folders[id]) return;
  if (id !== state.current) {
    state.back.push(state.current);
    state.forward = [];
    state.current = id;
    state.chosen = nothing;
    entered(id);
  }
  openWindow('files');
  draw();
  refreshShown();
}

/** A search closes: the window shows the folder from which it began. */
function leaveSearch(base) {
  const place = stay(base);
  while (state.back.length && [state.back.at(-1), state.current].includes(place)) state.back.pop();
  Object.assign(state, { current: place, chosen: nothing });
  draw();
  refreshShown();
}

/** Who goes back or up finds the folder chosen in which they were. */
function chooseFolder(target) {
  const item = folders[state.current].items.find((one) => one.target === target);
  state.chosen = item ? only(`${state.current}/${item.id}`) : nothing;
}

function step(from, to) {
  while (from.length && !folders[from.at(-1)]) from.pop();
  if (!from.length) return renderWindow('files');
  const old = state.current;
  to.push(old);
  state.current = from.pop();
  chooseFolder(old);
  entered(state.current);
  draw();
  refreshShown();
}

/* ---------- Two panes ---------- */

const PANE = ['current', 'back', 'forward', 'chosen', 'open'];

/** The keys, the menus and the sidebar work in the pane that was clicked last. */
function usePane(side) {
  if (!state.other || state.side === side || state.renaming) return;
  const mine = Object.fromEntries(PANE.map((key) => [key, state[key]]));
  Object.assign(state, state.other, { other: mine, side });
  draw();
}

function splitPanes(place) {
  if (state.other && !place) Object.assign(state, { other: null, side: 0 });
  else {
    const { current, open: unfolded } = state;
    const other = { ...fresh(), current: place || current, open: new Set(unfolded) };
    state.other = Object.fromEntries(PANE.map((key) => [key, other[key]]));
  }
  draw();
  refreshShown();
}

/** Goes to the folder that holds this one. */
function goUp() {
  const old = state.current;
  const parent = parentOf(old) ?? (old === 'home' ? null : 'home');
  if (!parent) return;
  goTo(parent);
  chooseFolder(old);
  draw();
}

function openItem(ref) {
  const item = findItem(ref);
  if (!item) return;
  if (placeOf(ref) === 'trash') return notify('files', item.name, 'Put this item back to open it.');
  if (openStandIn(ref)) return;
  if (item.kind === 'folder') return goTo(item.target);
  if (item.kind === 'app') return runAction('dock:open', item.target);
  if (item.path) return openFile(ref);
  noteOpened('', item);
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
  // A hidden file would not be there to see.
  if (findItem(ref)?.hidden && !prefs.filesHidden) runAction('files:toggle', 'filesHidden');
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
  const isLive = ['columns', 'gallery'].includes(here().view) || prefs.filesPreview;
  if (isLive && refs.length && isShown(placeOf(refs[0])) && $('[data-window="files"]')) draw();
  const names = new Set(refs);
  $$('[data-ref]')
    .filter((node) => !node.closest('.file-pane:not(.front)'))
    .forEach((node) => node.classList.toggle('selected', names.has(node.dataset.ref)));
  showStatus();
}

/** Chooses exactly these items. */
export const select = (refs) =>
  choose(refs.length ? { refs, lead: refs.at(-1), anchor: refs[0] } : nothing);

/** Everything that can be chosen together with an item, in the order in which it is shown. */
function orderAround(place) {
  if (getActive() !== 'files' || !isShown(place))
    return folders[place].items.map((item) => refOf(place, item));
  return orderOf({ ...paneOf(state), ...(here().view === 'columns' && { place }) });
}

/** One click selects and two open. A finger opens with one tap. */
function pick(ref) {
  if (state.renaming === ref) return;
  if (held.add || held.range) {
    lastPick = { ref: null, time: 0 };
    return choose(click(state.chosen, ref, held, orderAround(placeOf(ref))));
  }
  const now = performance.now();
  const again = lastPick.ref === ref && now - lastPick.time < 450;
  lastPick = { ref: again ? null : ref, time: now };
  if (again || matchMedia('(pointer: coarse)').matches) return openItem(ref);
  const item = findItem(ref);
  const inWindow = document.activeElement?.closest('[data-window="files"]');
  if (inWindow && here().view === 'columns' && !folders[state.current].virtual) {
    const place = item.kind === 'folder' ? item.target : placeOf(ref);
    if (place !== state.current) goTo(place);
  }
  choose(only(ref));
}

/** Where the files are that the keys choose: the pane in front, or the desktop. */
const areaInFront = () =>
  getActive() === 'files'
    ? ($('.file-pane.front') ?? $('[data-window="files"] .body'))
    : $('#desktop');

/** Chooses the first or the last file. The arrows begin with it when nothing is chosen yet. */
function pickEnd(isLast) {
  const node = document.activeElement;
  if (node !== document.body && !node.closest('[data-window="files"] .body, #desktop'))
    return false;
  const area = areaInFront();
  // In columns, the last one shows the folder that is open.
  const column = $$('.column', area).findLast((one) => $('[data-ref]', one));
  const nodes = $$('[data-ref]', column ?? area).filter((one) => one.offsetParent);
  const goal = nodes.at(isLast ? -1 : 0);
  if (!goal) return false;
  const { ref } = goal.dataset;
  choose(only(ref));
  $(`[data-ref="${ref}"]`, area)?.scrollIntoView({ block: isLast ? 'nearest' : 'end' });
  return true;
}

function stepSelection(key, range) {
  const place = placeOf(lead());
  const inFiles = getActive() === 'files';
  const area = areaInFront();
  // In columns the arrows stay in one of them.
  const own = !inFiles || here().view === 'columns' ? `[data-ref^="${place}/"]` : '[data-ref]';
  const nodes = $$(own, area).filter((node) => node.offsetParent);
  const node = nodes.find((one) => one.dataset.ref === lead());
  if (!node) return;
  if (inFiles && here().view === 'list' && !range && foldWithKey(key)) return;
  const next = neighbour(nodes, node, key);
  if (!next) return;
  const { ref } = next.dataset;
  choose(click(state.chosen, ref, { range }, orderAround(placeOf(ref))));
  const shown = $(`[data-ref="${ref}"]`, area);
  shown?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  // The ring of the keyboard goes along, so that there are never two marks.
  if (document.activeElement?.dataset.ref) shown?.focus({ preventScroll: true });
}

/** Shows what is in a folder below its row, or hides it again. */
function unfold(place, isOpen = !state.open.has(place)) {
  state.open = new Set(state.open);
  if (isOpen) state.open.add(place);
  else state.open.delete(place);
  draw();
  if (isOpen) refreshFolders(place);
}

/** In the list, the arrow to the right opens a folder in its place and the left one closes it. */
function foldWithKey(key) {
  if (key !== 'ArrowRight' && key !== 'ArrowLeft') return false;
  const item = findItem(lead());
  if (canUnfold(item) && state.open.has(item.target) !== (key === 'ArrowRight'))
    unfold(item.target, key === 'ArrowRight');
  else if (key === 'ArrowLeft' && placeOf(lead()) !== state.current) {
    const above = orderOf(paneOf(state)).find((ref) => findItem(ref)?.target === placeOf(lead()));
    if (above) choose(only(above));
  }
  return true;
}

/** Letters that are typed one after the other lead to the first file that begins with them. */
let typed = { text: '', time: 0 };
function pickByLetters(letter) {
  const now = performance.now();
  typed = { text: now - typed.time < 900 ? typed.text + letter : letter, time: now };
  const start = fold(typed.text);
  const place = getActive() === 'files' ? state.current : 'desktop';
  const ref = orderAround(place).find((one) => fold(findItem(one)?.name ?? '').startsWith(start));
  if (!ref) return;
  choose(only(ref));
  $(`[data-ref="${ref}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

/** Whether the window shows this folder. Columns also show the folders around the open one. */
function isShown(place) {
  if (place === state.current) return true;
  const { view } = here();
  if (view === 'list') return state.open.has(place);
  if (view !== 'columns') return false;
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
  if (place) select(orderAround(place));
  return Boolean(place);
}

/* ---------- Changes ---------- */

function changed(chosen) {
  state.chosen = keepOnly(chosen, findItem);
  if ($('[data-window="files"]')) draw();
  onChange();
}

/** Items that cannot be changed: folders of the system, the Trash, and disks for reading. */
const isFixed = (ref, item = findItem(ref)) =>
  !item ||
  isProtected(item) ||
  placeOf(ref) === 'trash' ||
  Boolean(diskOf(holderOf(ref))?.readOnly);

/** Does a change and selects the result. When it fails, the reason is shown. */
async function change(work, title) {
  let ref = null;
  try {
    ref = (await work()) ?? null;
  } catch (error) {
    notify('files', title, error.message);
  }
  changed(only(ref));
  return ref;
}

/**
 * Does the same with several items, one after the other, and selects what is new. What does not
 * work is told at the end and does not stop the others. `name` says what happens meanwhile.
 */
async function changeAll(refs, work, name = '') {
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
  const made = await finishBatch(batch);
  const more = problems.length > 1 ? ` (and ${problems.length - 1} more)` : '';
  if (problems.length) notify('files', title, problems[0] + more);
  changed(made.length ? { refs: made, lead: made.at(-1), anchor: made[0] } : nothing);
  return made;
}

const ways = {
  move: [moveItem, 'Moving'],
  copy: [copyItem, 'Copying'],
  alias: [makeAlias, ''],
};
/** Moves or copies items into a folder, or makes aliases of them there. */
const put = (refs, place, kind) =>
  changeAll(refs, (ref, batch) => ways[kind][0](ref, place, batch), ways[kind][1]);

/** What was dragged to a folder. On the desktop it lies where it was dropped. */
async function drop(refs, place, kind, point) {
  if (place === 'trash') return throwAway(refs);
  const made = await put(refs, place, kind);
  if (point && place === 'desktop' && made.length) placeOnDesktop(made, point);
}

function paste(target) {
  const place = target || state.current;
  if (!canPaste(place)) return;
  const { refs, cut } = clipboard;
  if (cut) clipboard = null;
  return put(refs, place, cut ? 'move' : 'copy');
}

async function throwAway(refs) {
  const left = [];
  await changeAll(refs, async (ref, batch) => {
    if ((await trashItem(ref, batch)) === false) left.push(ref);
  });
  // What is in the Trash now is not selected there.
  changed(nothing);
  if (left.length) askErase(left);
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
  ).then(() => changed(chosen));
}

const canPaste = (place) => !isClosed(place) && Boolean(clipboard?.refs.some(findItem));
export const canPasteOnDesktop = () => canPaste('desktop');

function startRename(ref) {
  const item = findItem(ref);
  if (!item || isFixed(ref, item)) return;
  state.renaming = ref;
  changed(only(ref));
  const input = $('.rename');
  if (!input) return void (state.renaming = null);
  input.focus();
  const title = titleOf(item);
  const dot = item.kind === 'folder' ? -1 : title.lastIndexOf('.');
  input.setSelectionRange(0, dot > 0 && item.kind !== 'launcher' ? dot : title.length);
}

function endRename(save) {
  const ref = state.renaming;
  if (!ref) return;
  const value = $('.rename')?.value ?? '';
  const item = findItem(ref);
  state.renaming = null;
  changed(only(ref));
  if (!save || !item || !value.trim() || value.trim() === titleOf(item)) return;
  const path = pathOf(ref);
  // The end of the name says what a launcher is, and nobody sees it.
  const name = titleOf(item) === item.name ? value : `${value.trim()}${LAUNCHER}`;
  change(async () => {
    await renameItem(ref, name);
    followFile(path, ref);
    return ref;
  }, item.name);
}

const askEmpty = () =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Empty Trash"><h2>Delete the items in the Trash forever?</h2><p>You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('files:empty')}>Empty Trash</button></div></div>`,
    { dim: true },
  );

/** Where a disk has no place for a Trash, nothing is deleted without this question. */
function askErase(refs) {
  doomed = refs;
  const what = refs.length > 1 ? nameOf(refs) : `“${esc(nameOf(refs))}”`;
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Delete forever"><h2>Delete ${what} forever?</h2><p>This disk has no Trash. You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('files:erase')}>Delete</button></div></div>`,
    { dim: true },
  );
}

async function newFolderIn(place) {
  const ref = await change(() => createFolder(place), 'New Folder');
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
      menuItem('Get Info', 'info:show', ref, { icon: 'info', disabled: !one }) +
      menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
      line +
      menuItem('Empty Trash…', 'files:empty-ask')
    );
  const fixed = refs.some((each) => isFixed(each));
  return (
    menuItem('Open', 'files:open', ref) +
    (one && item.kind === 'folder' && item.target
      ? menuItem('Open in New Tab', 'files:open-tab', item.target) +
        (state.other ? '' : menuItem('Open in Second Pane', 'files:split', item.target))
      : '') +
    (one && folders[placeOf(ref)].virtual
      ? menuItem('Show in Its Folder', 'files:show-path', pathOf(ref))
      : '') +
    (one ? openWithMenu(ref) : '') +
    (one && item.path && item.kind === 'picture'
      ? menuItem('Set as Wallpaper', 'photos:wallpaper', item.path)
      : '') +
    sendMenu(refs.map((each) => findItem(each)?.path).filter(Boolean)) +
    line +
    menuItem('Move to Trash', 'files:trash', ref, {
      keys: '⌘⌫',
      icon: 'trash',
      disabled: fixed,
    }) +
    line +
    menuItem('Get Info', 'info:show', ref, { icon: 'info', disabled: !one }) +
    menuItem('Rename', 'files:rename', ref, { keys: '↩', disabled: fixed || !one }) +
    menuItem('Duplicate', 'files:duplicate', ref, {
      keys: '⌘D',
      disabled: fixed,
    }) +
    archiveItems(refs) +
    menuItem('Quick Look', 'files:look', ref, { keys: 'Space', icon: 'eye' }) +
    aliasItems(ref, refs, { isFixed: isClosed(holderOf(ref)) }) +
    (one && item.kind === 'folder' && !item.alias && item.target
      ? menuItem(
          isInSidebar(item.target) ? 'Remove from Sidebar' : 'Add to Sidebar',
          'files:favourite',
          item.target,
        )
      : '') +
    line +
    menuItem('Cut', 'files:cut', ref, { keys: '⌘X', disabled: fixed }) +
    menuItem('Copy', 'files:copy', ref, { keys: '⌘C', disabled: item.kind === 'app' }) +
    (one && item.kind === 'folder'
      ? menuItem('Paste into Folder', 'files:paste', item.target, {
          disabled: !canPaste(item.target),
        })
      : '') +
    (item.kind === 'app' ? '' : line + tagRow(ref))
  );
}

const tagRow = (ref) =>
  `<div class="tags">${Object.entries(tags)
    .map(
      ([id, [name, color]]) =>
        `<button ${on('files:tag', `${ref}=${id}`)} aria-label="${name}" aria-pressed="${targets(ref).every((one) => findItem(one)?.tag === id)}" style="--color:${color}"></button>`,
    )
    .join('')}</div>`;

const placeMenu = () =>
  menuItem('New Folder', 'files:new', '', { disabled: isClosed(state.current) }) +
  menuItem('Paste', 'files:paste', '', { keys: '⌘V', disabled: !canPaste(state.current) }) +
  line +
  viewItems({ isSplit: Boolean(state.other) });

const goItems = () =>
  menuItem('Back', 'files:back', '', { keys: '⌘[', disabled: !state.back.length }) +
  menuItem('Forward', 'files:forward', '', { keys: '⌘]', disabled: !state.forward.length }) +
  menuItem('Enclosing Folder', 'files:up', '', { keys: '⌘↑', disabled: state.current === 'home' }) +
  line +
  [
    ['recents', '⇧⌘F'],
    ['documents', '⇧⌘O'],
    ['desktop', '⇧⌘D'],
    ['downloads', '⌥⌘L'],
    ['home', '⇧⌘H'],
    ['pictures', ''],
    ['music', ''],
    ['videos', ''],
    ['applications', '⇧⌘A'],
    ['network', '⇧⌘K'],
    ['trash', ''],
  ]
    .filter(([id]) => folders[id])
    .map(([id, keys]) => menuItem(folders[id].name, 'files:go', id, { icon: markOf(id), keys }))
    .join('') +
  line +
  submenu('Recent Folders', recentFolderItems(), { disabled: !prefs.recentFolders.length }) +
  menuItem('Go to Folder…', 'files:go-to', '', { keys: '⇧⌘G' }) +
  menuItem('Connect to Server…', 'servers:connect', '', { keys: '⌘K' }) +
  line +
  menuItem('Terminal', 'window:open', 'terminal', { icon: 'terminal' });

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
      menuItem('New Tab', 'tabs:new', 'files', { keys: '⌘T' }) +
      menuItem('Open', 'files:open', ref ?? '', { keys: '⌘↓', disabled: none }) +
      line +
      menuItem('Get Info', 'info:show', ref ?? '', {
        keys: '⌘I',
        icon: 'info',
        disabled: none || many,
      }) +
      menuItem('Rename', 'files:rename', ref ?? '', { disabled: fixed || many }) +
      menuItem('Duplicate', 'files:duplicate', ref ?? '', {
        keys: '⌘D',
        disabled: fixed,
      }) +
      (none ? '' : archiveItems(targets(ref))) +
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
      }),
    // The rows above these belong to text. The same keys work for a selected file, see onKey.
    Edit:
      menuItem('Cut Item', 'files:cut', ref ?? '', { disabled: fixed }) +
      menuItem('Copy Item', 'files:copy', ref ?? '', {
        disabled: none || item.kind === 'app' || placeOf(ref) === 'trash',
      }) +
      menuItem('Paste Item', 'files:paste', '', { disabled: !canPaste(state.current) }) +
      line +
      menuItem('Find…', 'files:find', '', { keys: '⌘F' }),
    View: viewItems({ isSplit: Boolean(state.other) }),
    afterView: { Go: goItems() },
  };
}

/** Folders that were open last, for the menu Go. The main ones are in it anyway. */
function rememberFolder(id) {
  const entry = folders[id] && !folders[id].virtual && entryOf(id);
  if (!entry || !/[/:]/.test(entry)) return;
  const others = prefs.recentFolders.filter((one) => one !== entry);
  setPref('recentFolders', [entry, ...others].slice(0, 10));
}
const recentFolderItems = () =>
  prefs.recentFolders
    .map((entry) => menuItem(esc(nameOfEntry(entry)), 'files:go-entry', entry, { icon: 'folder' }))
    .join('') +
  line +
  menuItem('Clear Menu', 'files:forget-folders');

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
  clipboard = { refs, cut: key === 'X' };
  return true;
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
    if (quickLookKey(event)) event.preventDefault();
    return;
  }
  if (clipboardKey(event)) return (event.preventDefault(), event.stopPropagation());
  if (layerIsOpen() || isText(event.target)) return;
  if (windowsKey(event)) return (event.preventDefault(), event.stopPropagation());
  const ref = leadInFront();
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  const isCovered = ['overview', 'locked'].some((one) => document.body.classList.contains(one));
  const inFront = !isCovered && (!getActive() || getActive() === 'files');
  if (inFront && event.key.length === 1 && event.key !== ' ' && !event.repeat)
    return pickByLetters(event.key);
  const isEnd = ['Home', 'End'].includes(event.key);
  if (inFront && (isEnd || (!ref && event.key.startsWith('Arrow')))) {
    if (pickEnd(event.key === 'End')) event.preventDefault();
    return;
  }
  if (!ref) return;
  if (event.key === ' ') openQuickLook(ref, state.chosen.refs);
  else if (event.key === 'Enter') state.chosen.refs.length === 1 && startRename(ref);
  else if (event.key === 'Delete') runAction('files:trash', ref);
  else if (event.key.startsWith('Arrow')) stepSelection(event.key, event.shiftKey);
  else return;
  event.preventDefault();
}

/** What the keys of Windows do in its Explorer, where the menus show the keys of a Mac. */
const windowsKeys = {
  '⌃L': () => runAction('files:go-to'),
  '⌃H': () => runAction('files:toggle', 'filesHidden'),
  '⌃E': () => runAction('files:find'),
  F3: () => runAction('files:find'),
  F5: () => refreshShown(),
  F6: () => state.other && usePane(1 - state.side),
  '⌫': () => step(state.back, state.forward),
  '⌥←': () => step(state.back, state.forward),
  '⌥→': () => step(state.forward, state.back),
  '⌥↑': goUp,
};
function windowsKey(event) {
  if (getActive() !== 'files') return false;
  const sign = signOf(event);
  const { ctrlKey, altKey, shiftKey, metaKey } = event;
  if (shiftKey || metaKey) return false;
  const run = windowsKeys[`${ctrlKey ? '⌃' : ''}${altKey ? '⌥' : ''}${sign}`];
  run?.();
  return Boolean(run);
}

const STARTED = new Date();

/** The places that a tab still needs: what it shows, and where Back and Forward lead. */
const shownIn = ({ current, back, forward, other }) => [
  current,
  ...back,
  ...forward,
  ...(other ? shownIn(other) : []),
];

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
      'files:cut': (ref) => (clipboard = { refs: targets(ref), cut: true }),
      'files:copy': (ref) => (clipboard = { refs: targets(ref), cut: false }),
      'files:paste': paste,
      'files:open-tab': (place) => (newTab('files', { current: place }), entered(place)),
      'files:split': splitPanes,
      'files:unfold': (place) => unfold(place),
      'files:go-entry': (entry) => goTo(placeOfEntry(entry)),
      'files:forget-folders': () => setPref('recentFolders', []),
      'files:forget': () =>
        forgetHistory()
          .then(() => refreshFolders('recents'))
          .then(draw),
      // One window holds everything, so another window is another tab in it.
      'files:window': () => (windows.has('files') ? newTab('files') : openWindow('files')),
      'files:look': (ref) =>
        quickLookIsOpen() ? closeQuickLook() : openQuickLook(ref, state.chosen.refs),
      'files:new': (place) => {
        if (place === 'desktop') return newFolderIn('desktop');
        openWindow('files');
        newFolderIn(isClosed(state.current) ? 'home' : state.current);
      },
      'files:rename': startRename,
      'files:duplicate': (ref) => changeAll(targets(ref), duplicateItem, 'Copying'),
      'files:trash': (ref) => throwAway(targets(ref)),
      'files:erase': erase,
      'files:put-back': (ref) => changeAll(targets(ref), putBack).then(() => changed(nothing)),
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
    initViews({ button: fileButton, find: findItem });
    initArrange({
      current: () => state.current,
      redraw: draw,
      toggled(key) {
        if (key === 'filesHidden') refreshShown().then(draw);
        draw();
      },
    });
    initGoTo({ current: () => state.current, reveal });
    initSearch({ current: () => state.current, go: goTo, leave: leaveSearch, redraw: draw });
    initSidebar({ redraw: draw });
    initPlaces({ current: () => state.current, redraw: draw });
    onWindowsChange(() => sweepSearches(tabStates('files').flatMap((tab) => shownIn(tab.state))));
    initServers({ changed: draw });
    initDisks({
      changed: () => changed(state.chosen),
      leave(path) {
        const isOnIt = (place) => `${folders[place]?.path}/`.startsWith(`${path}/`);
        if (isOnIt(placeOf(lead() ?? '')) && quickLookIsOpen()) closeQuickLook();
        // A film in the preview of a column would keep the disk busy.
        if (isOnIt(state.current)) Object.assign(state, { current: 'home', chosen: nothing });
        runAction('info:leave', path);
        runAction('photos:leave', path);
        runAction('music:leave', path);
      },
    });
    initArchiveMenu({ targets, select });
    initFileDrag({
      current: () => state.current,
      together: targets,
      drop,
      keep: announceFiles,
      enter: (place, node) => {
        const { side } = node.closest('.file-pane')?.dataset ?? {};
        if (side) usePane(Number(side));
        goTo(place);
      },
    });
    ({ addApp } = initAliases({
      targets,
      change,
      changeAll,
      reveal,
      place: (refs, point) => placeOnDesktop(refs, point),
    }));
    addContextMenu('[data-ref]', (element) => fileMenu(element.dataset.ref));
    addContextMenu('[data-window="files"] .sidebar [data-action="disks:open"]', ({ dataset }) =>
      diskMenu(dataset.value),
    );
    addContextMenu(
      '#desktop-icons > [data-action="files:go"], .path-bar [data-action="files:go"]',
      ({ dataset: { value: place } }) =>
        diskOf(place) && !parentOf(place)
          ? diskMenu(diskOf(place).id)
          : menuItem('Open', 'files:go', place) +
            menuItem('Open in New Tab', 'files:open-tab', place) +
            line +
            menuItem('Copy Path', 'files:copy-path', place),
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
      const side = target.closest('.file-pane')?.dataset.side;
      if (side) usePane(Number(side));
      const body = target.closest('.file-pane') ?? target.closest('[data-window="files"] .body');
      if (!body || target.closest('[data-ref], .list-head, .filter-bar, .file-preview')) return;
      const before = ctrlKey || metaKey || altKey || shiftKey ? state.chosen.refs : [];
      if (!before.length) select([]);
      // In columns and in the gallery there is no room for a box. A finger scrolls the list.
      const hasRoom = ['icons', 'list'].includes(here().view);
      const onBar = event.offsetX > target.clientWidth && target === body;
      if (event.button !== 0 || event.pointerType === 'touch' || !hasRoom || onBar) return;
      dragBox(event, body, { choose: (refs) => select([...new Set([...before, ...refs])]) });
    });
  },
};
