/**
 * Drags files to a folder, the sidebar, the desktop, the dock or the Trash. Ctrl copies them, Ctrl
 * with Shift makes aliases, and so do ⌥ and ⌥⌘ as on a Mac. To another disk files are copied, and
 * only moved with Shift. On the desktop, icons also get another place.
 */
import { $, $$ } from '../core/dom.js';
import { modifiersOf } from '../core/keys.js';
import {
  diskOf,
  findItem,
  fitsInto,
  folders,
  holderOf,
  isProtected,
  pathOf,
  placeOf,
} from '../data/folders.js';
import { aimAtDock, dropInDock, leaveDock } from '../shell/dock-drag.js';
import { carryOut, makeWayOut } from '../shell/outside-drag.js';
import { appZoneAt } from './drop-apps.js';
import { dropFavourites, favouriteAt } from './file-sidebar.js';
import { makeSpring } from './file-spring.js';
import { smallPicture } from './previews.js';

let current = () => 'home';
/** The window of Files that holds this element. */
const windowAt = (node) => node?.closest('[data-of="files"]')?.dataset.window;
/** What the desktop does itself: `move(nodes, dx, dy)` gives icons another place. */
let desktop = { move() {} };
export const setDesktop = (hooks) => (desktop = hooks);
/**
 * Other apps that take files: `look(event, items)` returns what would happen at this point, or null,
 * `leave()` takes away what it showed, and `take(goal, items)` does it. Items are { path, kind }.
 */
export const takers = [];

/** The folder under the pointer, and the element that shows it: { place, node }. */
export function targetAt({ clientX: x, clientY: y }) {
  const under = document.elementFromPoint(x, y);
  const file = under?.closest('[data-ref]');
  const item = file && findItem(file.dataset.ref);
  if (item?.kind === 'folder' && item.target) return { place: item.target, node: file };
  const link = under?.closest(
    ':is(.sidebar, .path-bar, .start-place) [data-action="files:go"], #dock [data-key="trash"], [data-disk][data-action="files:go"]',
  );
  if (link) return { place: link.dataset.value, node: link };
  // In columns every column is a folder of its own, and its files say which one.
  const column = under?.closest('.column')?.querySelector('[data-ref]');
  if (column) return { place: placeOf(column.dataset.ref) };
  // Photos shows what is in Pictures, so files go there, and the old ones stay where they are.
  const photos = under?.closest('[data-of="photos"] .body');
  if (photos) return { place: 'pictures', node: photos, kind: 'copy' };
  const pane = under?.closest('.file-pane');
  if (pane) return { place: pane.dataset.place };
  if (under?.closest('[data-of="files"] .body')) return { place: current(windowAt(under)) };
  if (under?.closest('#scene')) return { place: 'desktop' };
  return null;
}

/** What happens to files that are dropped with these keys: they move, are copied or get an alias. */
export function dropKind(event, isOtherDisk = false) {
  const { control, option, shift, command } = modifiersOf(event);
  if ((option && command) || (control && shift)) return 'alias';
  if (control || option) return 'copy';
  return isOtherDisk && !shift && !command ? 'copy' : 'move';
}

/** The end of a drag is not a click on what lies under it. */
export function swallowClick() {
  const swallow = (click) => click.stopPropagation();
  addEventListener('click', swallow, { capture: true, once: true });
  setTimeout(() => removeEventListener('click', swallow, { capture: true }));
}

const canBeFavourite = (item) => item?.kind === 'folder' && !item.alias;

/** Up to three pictures on each other, and how many there are. */
function drawPile(ghost, ref, refs) {
  const others = refs.filter((one) => one !== ref).slice(0, 2);
  ghost.innerHTML =
    [...others, ref].map((one) => smallPicture(findItem(one))).join('') +
    (refs.length > 1 ? `<b>${refs.length}</b>` : '');
}

/** Icons of the desktop keep their places to each other while they are dragged. */
function drawPlaces(ghost, nodes, { clientX, clientY }) {
  ghost.innerHTML = nodes
    .map((node) => {
      const { left, top, width } = node.firstElementChild.getBoundingClientRect();
      const at = `translate:${left - clientX + 32}px ${top - clientY + 32}px;width:${width}px`;
      return `<div style="${at}">${node.firstElementChild.outerHTML}</div>`;
    })
    .join('');
}

/**
 * `current(window)` is the open folder, `together(ref)` returns everything that goes along with an
 * item, `drop(refs, place, kind, event, window)` does the work, and `keep(refs)` hears what the
 * dock will hold.
 * `enter(place, node)` opens a folder on which the files rest.
 * `dress(ref, picture)` gives an item the icon that was dropped on the one in Get Info.
 */
export function initFileDrag({ current: open, together, drop, keep, enter, dress }) {
  current = open;
  // The browser would drag the picture itself.
  document.addEventListener('dragstart', (event) => {
    if (event.target.closest?.('[data-ref], #desktop-icons')) event.preventDefault();
  });
  document.addEventListener('pointerdown', (event) => {
    const button = event.target.closest('button[data-ref], #desktop-icons > button');
    // A finger scrolls the list instead.
    if (!button || event.button !== 0 || event.pointerType === 'touch') return;
    const { ref } = button.dataset;
    const item = ref && findItem(ref);
    const isOnDesktop = Boolean(button.closest('#desktop-icons'));
    // Apps have a way of their own, see shell/app-drag.js.
    const isFile = Boolean(item) && !isProtected(item) && placeOf(ref) !== 'trash';
    if (!isFile && !isOnDesktop) return;
    const refs = isFile
      ? together(ref).filter((one) => findItem(one) && !isProtected(findItem(one)))
      : [];
    const icons = isOnDesktop
      ? $$('#desktop-icons > *').filter(
          (node) => node === button || refs.includes(node.dataset.ref),
        )
      : [];
    const ghost = $('#file-ghost');
    let dragging = false;
    let target = null;
    let last = event;
    let isOut = false;
    let wayOut = null;
    const spring = makeSpring({ enter, after: () => dragging && look(last) });

    const kindFor = (e, place) =>
      dropKind(e, isFile && diskOf(place)?.id !== diskOf(holderOf(ref))?.id);
    const aim = (next) => {
      target?.node?.classList.remove('drop-target');
      target = next;
      target?.node?.classList.add('drop-target');
    };
    /** Whether the files can go there, and what happens to them. Null when nothing would. */
    const useful = (e, found) => {
      if (!found) return null;
      const { place } = found;
      const isHome = isOnDesktop && place === 'desktop' && !found.node;
      if (!isFile) return isHome ? { ...found, kind: 'place' } : null;
      const kind = found.kind ?? kindFor(e, place);
      if (place === 'trash')
        return diskOf(holderOf(ref))?.readOnly ? null : { ...found, kind: 'move' };
      if (folders[place]?.virtual) return null;
      if ((kind === 'move' || found.kind) && place === holderOf(ref))
        return isHome ? { ...found, kind: 'place' } : null;
      const fits = (one) => kind === 'alias' || !findItem(one) || fitsInto(findItem(one), place);
      return refs.every(fits) && !diskOf(place)?.readOnly && place !== 'applications'
        ? { ...found, kind }
        : null;
    };
    /** A picture can become the icon of the item in Get Info. */
    const well = (e) => {
      if (refs.length !== 1 || findItem(ref)?.kind !== 'picture') return null;
      const node = document.elementFromPoint(e.clientX, e.clientY)?.closest('.own-icon');
      return node && node.dataset.value !== ref ? { node, well: node.dataset.value } : null;
    };
    /** A window that takes files, such as a letter in Mail. */
    const zone = (e) => {
      const found = isFile && appZoneAt(document.elementFromPoint(e.clientX, e.clientY));
      const files = refs.map(findItem).filter(Boolean);
      const fits = found && files.every(({ path }) => path) && found.fits(files);
      return fits ? { node: found.node, give: () => found.give(files) } : null;
    };
    const items = () => refs.map((one) => ({ path: pathOf(one), kind: findItem(one)?.kind }));
    /** Another app under the pointer that wants the files. */
    const taken = (e) => {
      if (!isFile) return null;
      for (const taker of takers) {
        const goal = taker.look(e, items());
        if (goal) return { taker, goal };
        taker.leave();
      }
      return null;
    };
    const look = (e) => {
      const isTrash = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest('#dock [data-key="trash"]');
      const inDock =
        isFile &&
        (isTrash ? leaveDock() : aimAtDock(e.clientX, e.clientY, 'files', pathOf(refs[0])));
      const beside =
        isFile &&
        !inDock &&
        favouriteAt(
          e,
          refs.every((one) => canBeFavourite(findItem(one))),
        );
      aim(
        inDock
          ? { dock: true }
          : beside
            ? { beside }
            : (taken(e) ?? well(e) ?? zone(e) ?? useful(e, targetAt(e))),
      );
      if (isFile)
        spring.over(e, target?.place !== 'trash' && target?.node && target.place ? target : null);
      const kind = target?.dock ? '' : (target?.kind ?? '');
      ghost.classList.toggle('copying', kind === 'copy');
      ghost.classList.toggle('linking', kind === 'alias');
    };
    const move = (e) => {
      last = e;
      if (!dragging) {
        if (Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 6) return;
        dragging = true;
        ghost.classList.toggle('placed', isOnDesktop);
        if (isOnDesktop) drawPlaces(ghost, icons, event);
        else drawPile(ghost, ref, refs);
        icons.forEach((node) => node.classList.add('carried'));
        ghost.hidden = false;
        if (isFile) wayOut = makeWayOut(refs.map(pathOf), leave);
      }
      ghost.style.translate = `${e.clientX - 32}px ${e.clientY - 32}px`;
      look(e);
      wayOut?.look(e);
    };
    /** The browser carries the files on, so that other apps can take them. */
    const leave = (app) => {
      isOut = true;
      removeEventListener('pointermove', move);
      aim(null);
      spring.leave();
      leaveDock();
      favouriteAt(last, false);
      // It does not tell which keys are held, so those from before count.
      const { ctrlKey, altKey, shiftKey, metaKey } = last;
      const keys = { ctrlKey, altKey, shiftKey, metaKey };
      const at = ({ type, clientX, clientY }) => ({ type, clientX, clientY, ...keys });
      carryOut({
        ...{ ghost, app, x: last.clientX },
        over: (e) => look((last = at(e))),
        drop: (e) => end(at(e)),
        stop: () => dragging && end(at({ ...last, type: 'dragend' })),
      });
    };
    /** Another key changes what will happen, also while the pointer rests. */
    const onKeys = (e) => {
      if (e.type === 'keydown' && e.key === 'Escape') return cancel(e);
      if (!dragging || !['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) return;
      e.preventDefault();
      const { ctrlKey, altKey, shiftKey, metaKey } = e;
      const { clientX, clientY } = last;
      last = { clientX, clientY, ctrlKey, altKey, shiftKey, metaKey };
      look(last);
    };
    const end = (e) => {
      const isDone = e.type === 'pointerup' || e.type === 'drop';
      wayOut?.end();
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', end);
      removeEventListener('pointercancel', end);
      removeEventListener('keydown', onKeys, true);
      removeEventListener('keyup', onKeys, true);
      if (dragging && isDone) look(e);
      spring.leave();
      if (!dragging) return;
      ghost.hidden = true;
      ghost.innerHTML = '';
      icons.forEach((node) => node.classList.remove('carried'));
      dragging = false;
      const goal = isDone ? target : null;
      aim(null);
      if (!isOut) swallowClick();
      if (goal?.beside) return dropFavourites(refs.map(pathOf), goal.beside.at);
      favouriteAt(e, false);
      takers.forEach((taker) => taker.leave());
      if (goal?.dock) {
        keep(refs);
        dropInDock(refs.map(pathOf));
        return;
      }
      leaveDock();
      if (goal?.taker) return goal.taker.take(goal.goal, items());
      if (goal?.well) return dress(goal.well, ref);
      if (goal?.give) return goal.give();
      if (goal?.kind === 'place')
        desktop.move(icons, e.clientX - event.clientX, e.clientY - event.clientY);
      else if (goal) {
        const id = windowAt(document.elementFromPoint(e.clientX, e.clientY));
        drop(refs, goal.place, goal.kind, goal.node ? null : e, id);
      }
    };
    const cancel = (e) => {
      if (!dragging) return;
      e.preventDefault();
      e.stopPropagation();
      end(e);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', end);
    addEventListener('pointercancel', end);
    addEventListener('keydown', onKeys, true);
    addEventListener('keyup', onKeys, true);
  });
}
