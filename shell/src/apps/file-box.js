/** The box that is dragged over an empty place, in Files and on the desktop, to choose files. */
import { $, $$ } from '../core/dom.js';

const overlaps = (a, b) =>
  a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
/** So close to the edge, the list scrolls. */
const EDGE = 24;

/**
 * Follows the pointer from `event` on. `area` holds the files and may scroll. `choose(refs)` hears
 * about every change, and `click()` when the pointer did not move.
 */
export function dragBox(event, area, { choose, click = () => {} }) {
  const frame = $('#selection');
  const start = { x: event.clientX, y: event.clientY + area.scrollTop };
  let at = { x: event.clientX, y: event.clientY };
  let files = null;
  let last = '';
  let timer = null;

  /** Places are measured once, as if nothing was scrolled. */
  const measure = () =>
    $$('[data-ref]', area).map((node) => {
      const { left, right, top, bottom } = node.getBoundingClientRect();
      const down = area.scrollTop;
      return { ref: node.dataset.ref, left, right, top: top + down, bottom: bottom + down };
    });

  function draw() {
    const y = at.y + area.scrollTop;
    const box = {
      left: Math.min(start.x, at.x),
      right: Math.max(start.x, at.x),
      top: Math.min(start.y, y),
      bottom: Math.max(start.y, y),
    };
    const edge = area.getBoundingClientRect();
    const left = Math.max(edge.left, box.left);
    const top = Math.max(edge.top, box.top - area.scrollTop);
    const width = Math.min(edge.right, box.right) - left;
    const height = Math.min(edge.bottom, box.bottom - area.scrollTop) - top;
    frame.hidden = false;
    frame.style.cssText = `left:${left}px;top:${top}px;width:${Math.max(0, width)}px;height:${Math.max(0, height)}px`;
    const refs = files.filter((file) => overlaps(box, file)).map(({ ref }) => ref);
    if (refs.join() !== last) choose(refs);
    last = refs.join();
  }

  function scroll() {
    const { top, bottom } = area.getBoundingClientRect();
    const way = at.y < top + EDGE ? -1 : at.y > bottom - EDGE ? 1 : 0;
    const before = area.scrollTop;
    area.scrollTop += way * 12;
    if (area.scrollTop !== before) draw();
  }

  function move(e) {
    if (!files && Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 4) return;
    files ??= measure();
    timer ??= setInterval(scroll, 30);
    at = { x: e.clientX, y: e.clientY };
    draw();
  }

  function end(e) {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    clearInterval(timer);
    frame.hidden = true;
    if (!files && e.type === 'pointerup') click();
  }

  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}
