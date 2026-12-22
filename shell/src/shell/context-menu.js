import { $ } from '../core/dom.js';
import { closePopovers, togglePopover } from './overlays.js';

const providers = [];

/** Adds a menu for elements that match `selector`. `items` returns markup, or null for none. */
export const addContextMenu = (selector, items) => providers.push({ selector, items });

export function showContextMenu(x, y, html) {
  closePopovers();
  togglePopover('#context-menu');
  const menu = $('#context-menu');
  menu.innerHTML = html;
  const right = x + menu.offsetWidth > innerWidth - 6;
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
    for (const { selector, items } of providers) {
      const element = event.target.closest(selector);
      if (!element) continue;
      const html = items(element);
      if (html) return showContextMenu(event.clientX, event.clientY, html);
    }
    closePopovers();
  });
}
