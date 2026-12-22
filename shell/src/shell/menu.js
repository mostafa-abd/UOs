/** Markup shared by the menu bar menus and the context menus. */
import { on } from '../core/dom.js';
import { symbol } from '../art/icons.js';

export const item = (
  label,
  action,
  value = '',
  { keys = '', disabled = false, icon = '', checked = false } = {},
) =>
  `<button role="menuitem" ${on(action, value)} ${disabled ? 'disabled' : ''}><i>${checked ? symbol('check', 2.6) : icon && symbol(icon)}</i><span>${label}</span>${keys ? `<kbd>${keys}</kbd>` : ''}</button>`;

export const line = '<hr>';
