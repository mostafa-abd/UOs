import { registerActions, runAction } from '../core/actions.js';
import { $, $$, isSmallScreen } from '../core/dom.js';
import { isDark, prefs, resetPrefs, setPref } from '../core/prefs.js';
import { appName, iconFor } from '../data/apps.js';
import { item, line } from './menu.js';
import { togglePopover } from './overlays.js';
import { currentSpace, isDesktop, spaceIndex, spaces } from './spaces.js';
import { getActive, windows } from './windows.js';

const typing = () => Boolean(document.activeElement?.matches('input, textarea, [contenteditable]'));

const menus = {
  system: () =>
    item('About This Computer', 'window:open', 'about') +
    line +
    item('System Settings…', 'window:open', 'settings') +
    item('Store', 'window:open', 'store') +
    line +
    item('Restart…', 'power:ask-restart') +
    item('Shut Down…', 'power:ask-off') +
    line +
    item('Lock Screen', 'lock'),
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
    item('New Folder', 'files:new', '', { icon: 'plus' }) +
    item('New Note', 'notes:new', '', { icon: 'compose' }) +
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
    item('as Columns', 'files:view', 'columns', { checked: prefs.filesView === 'columns' }) +
    item('as Gallery', 'files:view', 'gallery', { checked: prefs.filesView === 'gallery' }) +
    line +
    item('Stage Manager', 'pref:toggle', 'stageManager', { checked: prefs.stageManager }) +
    item('Dark Appearance', 'theme:toggle', '', { checked: isDark() }),
  go: () =>
    [
      ['home', 'Home'],
      ['desktop', 'Desktop'],
      ['documents', 'Documents'],
      ['downloads', 'Downloads'],
      ['pictures', 'Pictures'],
    ]
      .map(([id, name]) => item(name, 'files:go', id, { icon: id }))
      .join('') +
    line +
    item('Terminal', 'window:open', 'terminal'),
  window: (id) =>
    item('Minimize', 'window:minimize', id ?? '', { disabled: !id }) +
    item('Full Screen', 'window:zoom', id ?? '', { disabled: !id }) +
    line +
    item('Mission Control', 'mission-control', '', { keys: 'F3' }) +
    item('Show Desktop', 'desktop:show', '', { keys: 'F11' }) +
    item('Previous Space', 'space:step', '-1', {
      keys: 'Ctrl ←',
      disabled: spaceIndex(currentSpace()) === 0,
    }) +
    item('Next Space', 'space:step', '1', {
      keys: 'Ctrl →',
      disabled: spaceIndex(currentSpace()) === spaces.length - 1,
    }) +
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
  // In full screen the bar waits above the edge until the pointer touches it.
  document.addEventListener('pointermove', ({ clientY }) => {
    const { classList } = document.body;
    if (isDesktop(currentSpace())) return classList.remove('menu-peek');
    if (clientY <= 1) classList.add('menu-peek');
    else if (clientY > 80 && $('#menu').hidden) classList.remove('menu-peek');
  });
  document.addEventListener('keydown', (event) => {
    const side = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (side && event.ctrlKey && !typing()) {
      event.preventDefault();
      return runAction('space:step', side);
    }
    if ($('#menu').hidden) return;
    const buttons = $$('#menu button:enabled');
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      const index = buttons.indexOf(document.activeElement);
      buttons.at((index + step + (index < 0 && step < 0 ? 1 : 0)) % buttons.length)?.focus();
    }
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
