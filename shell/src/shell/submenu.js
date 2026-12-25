import { $ } from '../core/dom.js';
import { isTurned, turnNow } from '../core/language.js';

/**
 * The menu that opens beside a row marked with `data-sub`. Its items wait in the <template>
 * right after that row. It is an element of its own, because glass inside glass cannot see
 * the page behind it.
 */
const DELAY = 130;
let timer;
let owner = null;

function close() {
  clearTimeout(timer);
  owner?.removeAttribute('aria-expanded');
  owner = null;
  $('#submenu').hidden = true;
}

/** All menus close together, so the owner may be out of date. */
export function submenuIsOpen() {
  const menu = $('#submenu');
  if (menu.hidden || menu.dataset.leaving || !owner?.isConnected) owner = null;
  return Boolean(owner);
}

export function openSubmenu(row, { focus = false } = {}) {
  if (!submenuIsOpen() || owner !== row) {
    close();
    owner = row;
    row.setAttribute('aria-expanded', 'true');
    const menu = $('#submenu');
    menu.getAnimations().forEach((animation) => animation.cancel());
    delete menu.dataset.leaving;
    menu.replaceChildren(row.nextElementSibling.content.cloneNode(true));
    menu.hidden = false;
    const box = row.getBoundingClientRect();
    turnNow();
    const right = isTurned()
      ? box.left - menu.offsetWidth < 6
      : box.right + menu.offsetWidth + 6 < innerWidth;
    menu.style.left = `${right ? box.right + 3 : box.left - menu.offsetWidth - 3}px`;
    menu.style.top = `${Math.max(30, Math.min(box.top - 5, innerHeight - menu.offsetHeight - 6))}px`;
  }
  if (focus) $('#submenu button:enabled')?.focus();
}

/** Goes back from the submenu to the row it belongs to. */
export function leaveSubmenu() {
  if (!submenuIsOpen()) return false;
  const row = owner;
  close();
  row.focus();
  return true;
}

export function initSubmenu() {
  document.addEventListener('pointerover', (event) => {
    const row = event.target.closest('.menu > button');
    if (!row) return;
    clearTimeout(timer);
    if (row.closest('#submenu') || (submenuIsOpen() && row === owner)) return;
    // A short wait lets the pointer cross other rows on its way into the submenu.
    if (row.matches('[data-sub]:enabled')) timer = setTimeout(() => openSubmenu(row), DELAY);
    else if (owner) timer = setTimeout(close, DELAY);
  });
  document.addEventListener('click', (event) => {
    const row = event.target.closest('[data-sub]');
    if (row) openSubmenu(row);
  });
}
