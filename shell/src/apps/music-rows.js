/**
 * The list of songs. A library can have thousands, so only the rows that can be seen are in the page,
 * and each has its place from the top. The window draws the empty list, and this fills it.
 */
import { $ } from '../core/dom.js';
import { patch } from '../core/patch.js';

export const HEIGHT = 36;
/** Rows above and below that are ready before they are scrolled to. */
const MORE = 8;

let now = null;

/** The empty list. `label` says what it is to a screen reader. */
export const emptyRows = (count, label) =>
  `<div class="song-list" data-key="rows" role="listbox" aria-multiselectable="true" aria-label="${label}" tabindex="0" style="height:${count * HEIGHT}px"></div>`;

function fill() {
  if (!now?.list.isConnected) return;
  const { list, body, count, draw } = now;
  let sheet = $(':scope > [data-extra]', list);
  if (!sheet) {
    sheet = document.createElement('div');
    sheet.dataset.extra = 'rows';
    sheet.role = 'presentation';
    list.append(sheet);
  }
  const top = body.scrollTop - list.offsetTop;
  const from = Math.max(0, Math.floor(top / HEIGHT) - MORE);
  const end = Math.min(count, Math.ceil((top + body.clientHeight) / HEIGHT) + MORE);
  let html = '';
  for (let at = from; at < end; at += 1) html += draw(at, `top:${at * HEIGHT}px`);
  patch(sheet, html);
}

let isWaiting = false;
function soon() {
  if (isWaiting) return;
  isWaiting = true;
  requestAnimationFrame(() => {
    isWaiting = false;
    fill();
  });
}

const sizes = new ResizeObserver(soon);

/** After each drawing of the window. `draw(at, style)` is the markup of one row. */
export function fillRows(element, count, draw) {
  const body = $('.body', element);
  const list = $('.song-list', body);
  if (!list) {
    now = null;
    return;
  }
  if (now?.body !== body) {
    sizes.disconnect();
    sizes.observe(body);
    body.addEventListener('scroll', soon, { passive: true });
  }
  now = { list, body, count, draw };
  fill();
}

/** The row under a point: its number, and whether the point is in its lower half. */
export function rowAt({ clientY }) {
  if (!now?.list.isConnected) return null;
  const y = clientY - now.list.getBoundingClientRect().top;
  const at = Math.floor(y / HEIGHT);
  if (at < 0) return { at: 0, isAfter: false };
  if (at >= now.count) return { at: now.count - 1, isAfter: true };
  return { at, isAfter: y % HEIGHT > HEIGHT / 2 };
}

export function showRow(at) {
  if (!now?.list.isConnected) return;
  const { body, list } = now;
  const top = list.offsetTop + at * HEIGHT;
  // The controls of the player lie over the last rows.
  const room = body.clientHeight - 90;
  if (top < body.scrollTop) body.scrollTop = top;
  else if (top + HEIGHT > body.scrollTop + room) body.scrollTop = top + HEIGHT - room;
  fill();
}
