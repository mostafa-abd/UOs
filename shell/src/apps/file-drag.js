/**
 * Drags files to a folder, the sidebar, the desktop or the Trash. With Ctrl they are copied. To
 * another disk they are copied too, and only moved with Shift.
 */
import { $ } from '../core/dom.js';
import { diskOf, findItem, fitsInto, isProtected, placeOf } from '../data/folders.js';
import { smallPicture } from './previews.js';

/** The folder under the pointer, and the element that shows it: { place, node }. */
function targetAt(x, y, current) {
  const under = document.elementFromPoint(x, y);
  const file = under?.closest('[data-ref]');
  const item = file && findItem(file.dataset.ref);
  if (item?.kind === 'folder') return { place: item.target, node: file };
  const link = under?.closest(
    '.sidebar [data-action="files:go"], #dock [data-key="trash"], [data-disk][data-action="files:go"]',
  );
  if (link) return { place: link.dataset.value, node: link };
  // In columns every column is a folder of its own, and its files say which one.
  const column = under?.closest('.column')?.querySelector('[data-ref]');
  if (column) return { place: placeOf(column.dataset.ref) };
  if (under?.closest('[data-window="files"] .body')) return { place: current() };
  if (under?.closest('#scene')) return { place: 'desktop' };
  return null;
}

/**
 * `current()` is the open folder, `together(ref)` returns everything that goes along with an item,
 * and `drop(refs, place, copy)` does the work.
 */
export function initFileDrag({ current, together, drop }) {
  // The browser would drag the picture itself.
  document.addEventListener('dragstart', (event) => {
    if (event.target.closest?.('[data-ref]')) event.preventDefault();
  });
  document.addEventListener('pointerdown', (event) => {
    const button = event.target.closest('button[data-ref]');
    // A finger scrolls the list instead.
    if (!button || event.button !== 0 || event.pointerType === 'touch') return;
    const { ref } = button.dataset;
    const item = findItem(ref);
    if (!item || isProtected(item) || placeOf(ref) === 'trash') return;
    const refs = together(ref).filter((one) => findItem(one) && !isProtected(findItem(one)));
    const ghost = $('#file-ghost');
    let dragging = false;
    let target = null;

    const copies = (e, place) =>
      e.ctrlKey || (!e.shiftKey && diskOf(place)?.id !== diskOf(placeOf(ref))?.id);
    const aim = (next) => {
      target?.node?.classList.remove('drop-target');
      target = next;
      target?.node?.classList.add('drop-target');
    };
    const move = (e) => {
      if (!dragging) {
        if (Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 6) return;
        dragging = true;
        const others = refs.filter((one) => one !== ref).slice(0, 2);
        ghost.innerHTML =
          [...others.map(findItem), item].map(smallPicture).join('') +
          (refs.length > 1 ? `<b>${refs.length}</b>` : '');
        ghost.hidden = false;
      }
      ghost.style.translate = `${e.clientX - 32}px ${e.clientY - 32}px`;
      const found = targetAt(e.clientX, e.clientY, current);
      const useful =
        found &&
        (e.ctrlKey || found.place !== placeOf(ref)) &&
        (found.place === 'trash'
          ? !diskOf(placeOf(ref))?.readOnly
          : refs.every((one) => !findItem(one) || fitsInto(findItem(one), found.place)));
      aim(useful ? found : null);
      ghost.classList.toggle(
        'copying',
        Boolean(target) && target.place !== 'trash' && copies(e, target.place),
      );
    };
    const end = (e) => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', end);
      removeEventListener('pointercancel', end);
      removeEventListener('keydown', cancel, true);
      if (!dragging) return;
      ghost.hidden = true;
      const place = e.type === 'pointerup' && target?.place;
      aim(null);
      // The end of a drag is not a click on what lies under it.
      const swallow = (click) => click.stopPropagation();
      addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => removeEventListener('click', swallow, { capture: true }));
      if (place) drop(refs, place, copies(e, place));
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
