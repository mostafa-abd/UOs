import { $ } from '../core/dom.js';
import { isTurned, turnNow } from '../core/language.js';
import { closePopovers, togglePopover } from './overlays.js';

const providers = [];
const depthOf = (element) => (element ? 1 + depthOf(element.parentElement) : 0);

/** Adds a menu for elements that match `selector`. `items` returns markup, or null for none. */
export const addContextMenu = (selector, items) => providers.push({ selector, items });

export function showContextMenu(x, y, html) {
  closePopovers();
  togglePopover('#context-menu');
  const menu = $('#context-menu');
  menu.innerHTML = html;
  turnNow();
  const right = isTurned() ? x - menu.offsetWidth > 6 : x + menu.offsetWidth > innerWidth - 6;
  const below = y + menu.offsetHeight > innerHeight - 6;
  menu.style.left = `${right ? Math.max(6, x - menu.offsetWidth) : x}px`;
  menu.style.top = `${below ? Math.max(30, y - menu.offsetHeight) : y}px`;
}

export function initContextMenus() {
  document.addEventListener('contextmenu', (event) => {
    if (
      event.defaultPrevented ||
      event.target.closest('input, textarea, [contenteditable], #banners')
    )
      return;
    event.preventDefault();
    // The innermost element counts: a file on the desktop comes before the desktop.
    const found = providers
      .map(({ selector, items }) => ({ element: event.target.closest(selector), items }))
      .filter(({ element }) => element)
      .sort((a, b) => depthOf(b.element) - depthOf(a.element));
    for (const { element, items } of found) {
      const html = items(element);
      if (html) return showContextMenu(event.clientX, event.clientY, html);
    }
    closePopovers();
  });
}
