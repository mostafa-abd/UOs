import { $, $$, on } from '../core/dom.js';
import { installed, system } from '../core/system.js';
import { diskIcon } from '../art/icons.js';
import { iconFor } from '../data/apps.js';
import { folders } from '../data/folders.js';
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

const overlaps = (a, b) =>
  a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

/** Drags a selection box over the desktop. A plain click shows or hides the desktop. */
function startBox(event) {
  if (
    event.button !== 0 ||
    !event.target.closest('#scene') ||
    event.target.closest('button, input')
  )
    return;
  select(null);
  const frame = $('#selection');
  const { clientX: x, clientY: y } = event;
  let moved = false;
  const move = (e) => {
    if (!moved && Math.hypot(e.clientX - x, e.clientY - y) < 4) return;
    moved = true;
    const box = {
      left: Math.min(x, e.clientX),
      top: Math.min(y, e.clientY),
      right: Math.max(x, e.clientX),
      bottom: Math.max(y, e.clientY),
    };
    frame.hidden = false;
    frame.style.cssText = `left:${box.left}px;top:${box.top}px;width:${box.right - box.left}px;height:${box.bottom - box.top}px`;
    for (const icon of $$('#desktop-icons [data-ref]'))
      icon.classList.toggle('selected', overlaps(box, icon.getBoundingClientRect()));
  };
  const end = (e) => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    frame.hidden = true;
    if (!moved && e.type === 'pointerup') return toggleDesktop();
    const picked = $$('#desktop-icons .selected');
    if (picked.length === 1) select(picked[0].dataset.ref);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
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
