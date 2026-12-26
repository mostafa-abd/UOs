/**
 * Menus for real apps. The page cannot reach into them, so a menu row presses the keys that the
 * app itself knows for it. Which keys a name stands for is written in system/src/windows.rs.
 */
import { registerActions } from '../core/actions.js';
import { call } from '../core/system.js';
import { appName } from '../data/apps.js';
import { pinItem } from './dock.js';
import { writingRows } from './insert-panel.js';
import { item, line } from './menu.js';
import { newDocumentRows } from './office-window.js';
import { playerMenus } from './player-menus.js';
import { endPeek } from './real-full.js';
import { isFull } from './real-windows.js';
import { servicesMenu } from './services.js';
import { placeFrontRows } from './snap.js';

const press = (label, name, keys) => item(label, 'real:press', name, { keys });

const edit = () =>
  press('Undo', 'undo', '⌃Z') +
  press('Redo', 'redo', '⇧⌃Z') +
  line +
  press('Cut', 'cut', '⌃X') +
  press('Copy', 'copy', '⌃C') +
  press('Paste', 'paste', '⌃V') +
  item('Paste as Plain Text', 'paste:plain', '', { keys: '⌃⌥⌘V' }) +
  press('Select All', 'select-all', '⌃A') +
  line +
  writingRows() +
  line +
  press('Find…', 'find', '⌃F');

const zoom = () =>
  press('Zoom In', 'zoom-in', '⌃+') +
  press('Zoom Out', 'zoom-out', '⌃-') +
  press('Actual Size', 'zoom-reset', '⌃0');

const own = {
  player: playerMenus,
  browser: () => ({
    File:
      press('New Tab', 'new-tab', '⌃T') +
      press('New Window', 'new-window', '⌃N') +
      press('New Private Window', 'new-private-window', '⇧⌃N') +
      line +
      press('Close Tab', 'close-tab', '⌃W') +
      line +
      press('Print…', 'print', '⌃P'),
    Edit: edit(),
    View: press('Reload Page', 'reload', '⌃R') + line + zoom(),
    History:
      press('Back', 'back', '⌥←') +
      press('Forward', 'forward', '⌥→') +
      line +
      press('Show History', 'history', '⌃H') +
      press('Reopen Last Closed Tab', 'reopen-tab', '⇧⌃T'),
    Bookmarks:
      press('Add Bookmark…', 'bookmark', '⌃D') + press('Show Bookmarks', 'bookmarks', '⇧⌃O'),
  }),
  office: () => ({
    File:
      newDocumentRows() +
      line +
      item('Office Home', 'office:home') +
      line +
      press('Save', 'save', '⌃S') +
      press('Print…', 'print', '⌃P'),
    Edit: edit(),
  }),
  terminal: () => ({
    File:
      press('New Tab', 'terminal-new-tab', '⇧⌃T') +
      press('New Window', 'terminal-new-window', '⇧⌃N') +
      line +
      press('Close Tab', 'terminal-close-tab', '⇧⌃W'),
    Edit:
      press('Copy', 'terminal-copy', '⇧⌃C') +
      press('Paste', 'terminal-paste', '⇧⌃V') +
      line +
      press('Find…', 'terminal-find', '⇧⌃F'),
    beforeView: { Format: item('Fonts…', 'font:open', 'terminal', { icon: 'letters' }) },
    View:
      zoom() +
      line +
      press('Show Next Tab', 'terminal-next-tab', '⌃⇥') +
      press('Show Previous Tab', 'terminal-last-tab', '⌃⇧⇥'),
  }),
};

/** In the same form as `menusOf` in menus.js, without the menu of the system. */
export const realMenus = (id) => ({
  app:
    servicesMenu() +
    line +
    item(`Hide ${appName(id)}`, 'window:hide', id) +
    pinItem(id) +
    line +
    item(`Quit ${appName(id)}`, 'window:close', id, { keys: '⌘Q' }),
  ...(own[id]?.() ?? { Edit: edit() }),
  Window:
    item('Minimize', 'window:minimize', id, { keys: '⌘M' }) +
    placeFrontRows() +
    item(isFull(id) ? 'Exit Full Screen' : 'Enter Full Screen', 'window:zoom', id, {
      keys: '⌃⌘F',
    }) +
    line +
    item('Close', 'window:close', id),
});

export const initRealMenus = () =>
  registerActions({
    // The menu closes first and the app gets the keyboard back. Then the keys reach it.
    'real:press': (name) => {
      endPeek();
      setTimeout(() => call('windows.press', name).catch((error) => console.error(error)), 350);
    },
  });
