import { $, on } from '../core/dom.js';
import { installed, system } from '../core/system.js';
import { diskIcon } from '../art/icons.js';
import { iconFor } from '../data/apps.js';
import { folders } from '../data/folders.js';
import { dragBox } from '../apps/file-box.js';
import { diskButtons } from '../apps/file-disks.js';
import { canPasteOnDesktop, fileButton, select } from '../apps/files.js';
import { addContextMenu } from './context-menu.js';
import { item, line } from './menu.js';
import { toggleDesktop } from './show-desktop.js';
import { renderDesktopWidgets } from './widgets.js';

/** Only while the system runs from its medium. */
const installerIcon =
  system && !installed
    ? `<button ${on('window:open', 'setup')}>${iconFor('setup')}<span>Install Universal OS</span></button>`
    : '';

export function renderDesktopIcons() {
  $('#desktop-icons').innerHTML =
    `<button ${on('files:go', 'home')}>${diskIcon()}<span>System Disk</span></button>` +
    diskButtons() +
    installerIcon +
    folders.desktop.items.map((entry) => fileButton('desktop', entry)).join('');
}

export function renderDesktop() {
  renderDesktopIcons();
  renderDesktopWidgets();
}

/** Drags a selection box over the desktop. A plain click shows or hides the desktop. */
function startBox(event) {
  const scene = event.target.closest('#scene');
  if (event.button !== 0 || !scene || event.target.closest('button, input')) return;
  select([]);
  dragBox(event, scene, { choose: select, click: () => toggleDesktop() });
}

export function initDesktop() {
  document.addEventListener('pointerdown', startBox);
  addContextMenu(
    '#scene',
    () =>
      item('New Folder', 'files:new', 'desktop') +
      item('Paste', 'files:paste', 'desktop', { keys: '⌘V', disabled: !canPasteOnDesktop() }) +
      line +
      item('Change Wallpaper…', 'settings:open', 'wallpaper', { icon: 'pictures' }) +
      item('Edit Widgets…', 'widgets:edit', '', { icon: 'widgets' }) +
      line +
      item('Show Desktop', 'desktop:show', '', { keys: 'F11' }) +
      item('Mission Control', 'mission-control', '', { keys: 'F3' }) +
      item('Desktop &amp; Dock Settings…', 'settings:open', 'dock'),
  );
}
