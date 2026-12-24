/**
 * Drags an app out of the list of all apps, the search, the Store or the Applications folder: into
 * the dock, onto the desktop or into a folder.
 */
import { $ } from '../core/dom.js';
import { iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { diskOf, findItem } from '../data/folders.js';
import { systemApps } from '../data/system-apps.js';
import { swallowClick, targetAt } from '../apps/file-drag.js';
import { aimAtDock, dropInDock, flyTo, gapBox, leaveDock } from './dock-drag.js';
import { closeLayer } from './overlays.js';

const LISTS = '#app-grid button[data-action="launch"], #results button[data-action="launch"]';
const SIZE = 56;

/** The app that a row of the Store is about, when it is installed. */
export function appOfRow(row) {
  const button = row.querySelector('[data-action="app:open"], [data-action="launch"]');
  return button?.dataset.value ?? null;
}

/** The app under the pointer, or null. */
function appAt({ target }) {
  const tile = target.closest(LISTS);
  if (tile) return tile.dataset.value;
  const file = target.closest('button[data-ref]');
  const item = file && findItem(file.dataset.ref);
  if (item?.kind === 'app') return item.target;
  const row = target.closest('.store-row');
  return row && !target.closest('button') ? appOfRow(row) : null;
}

/** The folder under the pointer that an app can be put into, or null. The desktop is one too. */
export function folderAt(event) {
  const found = targetAt(event);
  const isClosed =
    !found || ['trash', 'applications'].includes(found.place) || diskOf(found.place)?.readOnly;
  return isClosed ? null : found;
}

/** `addApp(id, place, point)` makes the launcher. */
export function initAppDrag({ addApp }) {
  document.addEventListener('dragstart', (event) => {
    if (event.target.closest?.(`${LISTS}, .store-row`)) event.preventDefault();
  });
  document.addEventListener('pointerdown', (event) => {
    if (event.button !== 0 || event.pointerType === 'touch') return;
    const id = appAt(event);
    if (!id || !(systemApps[id] || findApp(id))) return;
    const ghost = $('#dock-ghost');
    let dragging = false;
    let target = null;

    const aim = (next) => {
      target?.node?.classList.remove('drop-target');
      target = next;
      target?.node?.classList.add('drop-target');
    };
    const begin = () => {
      dragging = true;
      ghost.innerHTML = iconFor(id);
      ghost.style.width = `${SIZE}px`;
      ghost.hidden = false;
      document.body.classList.add('carrying-app');
      // The list goes out of the way, so the dock and the desktop can be reached.
      if (event.target.closest('#layer')) closeLayer();
    };
    const move = (e) => {
      if (!dragging) {
        if (Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 7) return;
        begin();
      }
      ghost.style.translate = `${e.clientX - SIZE / 2}px ${e.clientY - SIZE / 2}px`;
      const inDock = aimAtDock(e.clientX, e.clientY, 'apps', id);
      aim(inDock ? { dock: true } : folderAt(e));
      ghost.classList.toggle('adding', Boolean(target && !target.dock));
    };
    const end = (e) => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', end);
      removeEventListener('pointercancel', end);
      removeEventListener('keydown', cancel, true);
      if (!dragging) return;
      const goal = e.type === 'pointerup' ? target : null;
      aim(null);
      swallowClick();
      const finish = () => {
        ghost.hidden = true;
        ghost.classList.remove('adding');
        document.body.classList.remove('carrying-app');
        if (goal?.dock) dropInDock([id]);
        else leaveDock();
        if (goal?.place) addApp(id, goal.place, goal.node ? null : e);
      };
      const box = goal?.dock && gapBox();
      const effect = box
        ? { translate: `${box.left + (box.width - SIZE) / 2}px ${box.top}px` }
        : goal
          ? { scale: 0.9 }
          : { scale: 0.7, opacity: 0 };
      flyTo(ghost, effect, 160, finish);
    };
    const cancel = (e) => {
      if (e.key !== 'Escape' || !dragging) return;
      e.preventDefault();
      e.stopPropagation();
      end(e);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', end);
    addEventListener('pointercancel', end);
    addEventListener('keydown', cancel, true);
  });
}
