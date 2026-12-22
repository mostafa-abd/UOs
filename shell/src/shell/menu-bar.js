import { registerActions, runAction } from '../core/actions.js';
import { $, $$, isSmallScreen, on } from '../core/dom.js';
import { isDark, prefs, resetPrefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { appName, iconFor } from '../data/apps.js';
import { togglePopover } from './overlays.js';
import { getActive, windows } from './windows.js';

const item = (
  label,
  action,
  value = '',
  { keys = '', disabled = false, icon = '', checked = false } = {},
) =>
  `<button role="menuitem" ${on(action, value)} ${disabled ? 'disabled' : ''}><i>${checked ? symbol('check', 2.6) : icon}</i><span>${label}</span><kbd>${keys}</kbd></button>`;
const line = '<hr>';
const typing = () => /^(TEXTAREA|INPUT)$/.test(document.activeElement?.tagName);

const menus = {
  system: () =>
    item('About This Computer', 'window:open', 'about') +
    line +
    item('System Settings…', 'window:open', 'settings') +
    item('Store', 'window:open', 'store') +
    line +
    item('Lock Screen', 'lock') +
    item('Restart Prototype…', 'restart'),
  app: (id) =>
    id
      ? item(`About ${appName(id)}`, 'window:open', 'about') +
        line +
        item(`Hide ${appName(id)}`, 'window:minimize', id) +
        line +
        item(`Quit ${appName(id)}`, 'window:close', id)
      : item('Settings…', 'window:open', 'settings') +
        line +
        item('Change Wallpaper…', 'settings:open', 'wallpaper'),
  file: (id) =>
    item('New Files Window', 'window:open', 'files') +
    item('New Note', 'notes:new') +
    line +
    item('Close Window', 'window:close', id ?? '', { disabled: !id }),
  edit: () => {
    const disabled = !typing();
    const edit = (label, command, keys) => item(label, 'edit', command, { keys, disabled });
    return (
      edit('Undo', 'undo', 'Ctrl Z') +
      edit('Redo', 'redo', 'Ctrl Y') +
      line +
      edit('Cut', 'cut', 'Ctrl X') +
      edit('Copy', 'copy', 'Ctrl C') +
      edit('Select All', 'selectAll', 'Ctrl A')
    );
  },
  view: () =>
    item('as Icons', 'files:view', 'icons', { checked: prefs.filesView === 'icons' }) +
    item('as List', 'files:view', 'list', { checked: prefs.filesView === 'list' }) +
    line +
    item('Dark Appearance', 'theme:toggle', '', { checked: isDark() }),
  go: () =>
    [
      ['home', 'Home'],
      ['documents', 'Documents'],
      ['downloads', 'Downloads'],
      ['pictures', 'Pictures'],
    ]
      .map(([id, name]) => item(name, 'files:go', id, { icon: symbol(id) }))
      .join('') +
    line +
    item('Terminal', 'window:open', 'terminal'),
  window: (id) =>
    item('Minimize', 'window:minimize', id ?? '', { disabled: !id }) +
    item('Full Screen', 'window:zoom', id ?? '', { disabled: !id }) +
    line +
    item('Mission Control', 'mission-control', '', { keys: 'F3' }) +
    (windows.size ? line : '') +
    [...windows.keys()]
      .map((key) => item(appName(key), 'window:open', key, { checked: key === id }))
      .join(''),
  help: () =>
    item('Search', 'search', '', { keys: 'Ctrl K' }) +
    item('Try Installing a Windows App', 'files:go', 'downloads'),
};

function openMenu(name, button) {
  if (!togglePopover('#menu', button)) return;
  const menu = $('#menu');
  menu.innerHTML = menus[name](getActive());
  menu.style.left = `${Math.max(6, Math.min(button.getBoundingClientRect().left, innerWidth - menu.offsetWidth - 6))}px`;
}

export function updateClock() {
  const now = new Date();
  const time = now.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  const date = now
    .toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })
    .replace(',', '');
  $('#clock').textContent = isSmallScreen() ? time : `${date}\u2002${time}`;
}

export function renderMenuBar() {
  $('#app-menu').textContent = getActive() ? appName(getActive()) : 'Files';
  $('#menu-wifi').hidden = !prefs.menuWifi;
  $('#menu-battery').hidden = !prefs.menuBattery;
  $('#menu-focus').hidden = !prefs.focus;
}

/** A live activity: a small progress pill in the menu bar while something runs. */
export function showActivity(id, progress) {
  const pill = $('#activity');
  if (progress == null) {
    pill.hidden = true;
    return;
  }
  if (pill.dataset.value !== id || pill.hidden) {
    pill.dataset.value = id;
    pill.innerHTML = `${iconFor(id)}<span>Installing</span><svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="7.500"/><circle class="value" cx="10" cy="10" r="7.500" pathLength="100"/></svg>`;
    pill.setAttribute('aria-label', `Installing ${appName(id)}`);
    pill.hidden = false;
  }
  $('.value', pill).style.strokeDasharray = `${progress} 100`;
}

export function initMenuBar() {
  const bar = $('#menu-bar');
  // Keep the text field focused, so the Edit menu can act on it.
  for (const element of [bar, $('#menu')])
    element.addEventListener('mousedown', (e) => e.preventDefault());
  bar.addEventListener('pointerover', (event) => {
    const button = event.target.closest('[data-action="menu"]');
    if (button && !$('#menu').hidden && button.getAttribute('aria-expanded') !== 'true') {
      openMenu(button.dataset.value, button);
    }
  });
  document.addEventListener('keydown', (event) => {
    if ($('#menu').hidden) return;
    const buttons = $$('#menu button:enabled');
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      const index = buttons.indexOf(document.activeElement);
      buttons.at((index + step + (index < 0 && step < 0 ? 1 : 0)) % buttons.length)?.focus();
    }
    const side = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (side) {
      const all = $$('#menu-bar [data-action="menu"]').filter((b) => b.offsetParent);
      const now = all.findIndex((b) => b.getAttribute('aria-expanded') === 'true');
      const target = all.at((now + side) % all.length);
      runAction('menu', target.dataset.value, target);
    }
  });
  registerActions({
    menu: openMenu,
    restart: resetPrefs,
    edit: (command) => document.execCommand(command),
    'theme:toggle': () => setPref('theme', isDark() ? 'light' : 'dark'),
  });
}
