import { runAction } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { keysOf } from '../core/keys.js';
import { flashTitle } from './menu-bar.js';
import { menusOf } from './menus.js';
import { layerIsOpen } from './overlays.js';
import { getActive } from './windows.js';

/** Shortcuts that work everywhere and belong to no menu. */
const everywhere = {
  '⌘Space': ['search'],
  '⌃Space': ['search'],
  F3: ['mission-control'],
  '⌃↑': ['mission-control'],
  '⌃↓': ['mission-control:app'],
  F4: ['launcher'],
  F11: ['desktop:show'],
  '⌃←': ['space:step', '-1'],
  '⌃→': ['space:step', '1'],
  '⌃⇧⎋': ['force-quit'],
  '⌥⌘D': ['dock:toggle-hide'],
  '⇧⌘3': ['capture:picture'],
  '⇧⌘4': ['capture:area'],
  '⇧⌘5': ['capture:tools'],
  '⇧⌘[': ['tabs:step', '-1'],
  '⇧⌘]': ['tabs:step', '1'],
};

/** Finds the menu row with these keys. A disabled row keeps its keys to itself. */
function findRow(keys) {
  const holder = document.createElement('template');
  for (const [name, html] of Object.entries(menusOf(getActive()))) {
    if (!html.includes(keys)) continue;
    holder.innerHTML = html;
    const row = holder.content.querySelector(`[data-keys="${CSS.escape(keys)}"]`);
    if (row) return { name, row };
  }
  return null;
}

function onKey(event) {
  if (event.defaultPrevented || event.getModifierState('AltGraph')) return;
  const keys = keysOf(event);
  if (!keys) return;
  if (document.body.classList.contains('locked') || !$('#power').hidden) return;
  const direct = everywhere[keys];
  if (direct) {
    event.preventDefault();
    if (!event.repeat) runAction(...direct);
    return;
  }
  // In Files the same keys pick a view, and its menu says so.
  const place = keys.match(/^⌘([1-9])$/)?.[1];
  if (place && ['browser', 'terminal'].includes(getActive())) {
    event.preventDefault();
    return runAction('tabs:at', place);
  }
  const found = findRow(keys);
  if (!found) return;
  event.preventDefault();
  const { name, row } = found;
  const covered = layerIsOpen() || document.body.classList.contains('overview');
  if (row.disabled || (covered && name !== 'Edit')) return;
  flashTitle(name);
  runAction(row.dataset.action, row.dataset.value, row);
}

export const initShortcuts = () => document.addEventListener('keydown', onKey);
