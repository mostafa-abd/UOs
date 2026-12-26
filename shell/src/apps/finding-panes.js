/** System Settings › Files and › Search. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { keysFor } from '../core/shortcuts.js';
import { system } from '../core/system.js';
import { knowsRates, ratesFrom } from '../data/currencies.js';
import { folders, placeAt } from '../data/folders.js';
import { entryOf, nameOfEntry } from '../data/sidebar-places.js';
import { renderWindow, windows } from '../shell/windows.js';
import { chooseFolder } from './file-dialog.js';
import { hides } from './file-sidebar.js';
import { tagSettings } from './file-tags.js';
import { keycaps } from './keys-recorder.js';
import {
  button,
  group,
  heading,
  intro,
  row,
  select,
  switchRow,
  toggle,
  value,
} from './settings-rows.js';

/** Through the menu of Files, so that both do the same. */
const view = (key, name, detail) => switchRow(name, prefs[key], on('files:toggle', key), detail);
const place = (id, name) => switchRow(name, !hides(id), on('files:hide-row', id));

/** The start page, the main folders, and the folder that was chosen if it is another one. */
function startOptions() {
  const main = ['start', 'home', 'desktop', 'documents', 'downloads', 'pictures', 'recents'];
  const options = main.filter((id) => folders[id]).map((id) => [id, folders[id].name]);
  const { filesStart: now } = prefs;
  return main.includes(now) ? options : [...options, [esc(now), esc(nameOfEntry(now))]];
}

export const filesPane = () =>
  intro('files', 'How the window of Files looks and what it shows.') +
  heading('Items') +
  group(
    view('filesFoldersFirst', 'Folders first', 'Before the files, regardless of the order'),
    view('filesRelativeDates', 'Show “Today” and “Yesterday”', 'In lists, in place of the date'),
    view('filesEndings', 'File name endings', 'Show “.pdf”, “.jpg” and all others'),
    view('filesHidden', 'Hidden files', 'Their names begin with a dot. Most belong to apps'),
  ) +
  heading('Window') +
  group(
    view('filesSidebar', 'Sidebar'),
    view('filesPath', 'Path bar', 'The path to the open folder, below the files'),
    view('filesStatus', 'Status bar', 'How many items, their size and the free space'),
    view('filesPreview', 'Preview', 'A large preview of the selected item, beside the files'),
  ) +
  heading('New Windows') +
  group(
    select('filesStart', 'Open', startOptions(), 'New windows and tabs begin with this folder'),
    row('Another folder', button('files:choose-start', '', 'Choose…')),
  ) +
  heading('In the Sidebar') +
  group(
    place('start', 'Start'),
    place('recents', 'Recents'),
    place('home', 'Home'),
    ...(system ? [place('network', 'Network')] : []),
    place('tags', 'Tags'),
    place('trash', 'Trash'),
  ) +
  group(
    row(
      'Favorites',
      button('files:first-favourites', '', 'Restore'),
      'Drag folders into the sidebar to add them, and up or down to sort them',
    ),
    row('Recents', button('files:forget', '', 'Clear'), 'Forget which files were opened'),
  ) +
  tagSettings();

const skipRow = (path) =>
  row(
    `<span dir="auto">${esc(path.slice(path.lastIndexOf('/') + 1))}</span>`,
    button('search:unskip', path, 'Remove'),
    path.includes('/') ? esc(path.replaceAll('/', ' › ')) : 'Home',
  );

export const searchPane = () =>
  intro('search', 'Finds apps, files, settings and more, and calculates sums, units and times.') +
  group(value('Open Search', keysFor('search').map(keycaps).join('') || 'Off')) +
  heading('What It Finds') +
  group(
    toggle('searchFiles', 'Files and folders'),
    toggle('searchInside', 'Contents of files', 'Text, PDF and office documents'),
    toggle('searchRecent', 'Recent files', 'Before you type'),
    toggle('searchOwn', 'Events, reminders and notes'),
    toggle(
      'searchWeb',
      'Search the web',
      'Only opens your browser. Nothing is sent while you type',
    ),
    toggle(
      'askRates',
      'Exchange rates',
      `From open.er-api.com, once a day when you ask for one${prefs.askRates && knowsRates() ? `. The last are of ${ratesFrom()}` : ''}`,
    ),
  ) +
  heading('Excluded Folders') +
  group(
    ...prefs.searchSkips.map(skipRow),
    row(prefs.searchSkips.length ? '' : 'None', button('search:skip', '', 'Add…')),
  ) +
  '<p class="setting-note">There is no index: the computer searches when you ask, and does nothing in between.</p>';

export function initFindingPanes() {
  registerActions({
    'files:choose-start': async () => {
      const chosen = await chooseFolder(system ? '' : 'home', 'Choose');
      if (chosen !== null) setPref('filesStart', entryOf(system ? placeAt(chosen) : chosen));
    },
    'search:skip': async () => {
      const path = await chooseFolder(system ? '' : 'home', 'Leave Out');
      if (path && !prefs.searchSkips.includes(path))
        setPref('searchSkips', [...prefs.searchSkips, path]);
    },
    'search:unskip': (path) =>
      setPref(
        'searchSkips',
        prefs.searchSkips.filter((one) => one !== path),
      ),
  });
  // The menus of Files change the same switches while Settings is open.
  onPrefChange((key) => {
    if (/^(files|sidebar|search|askRates|currency)/.test(key) && windows.has('settings'))
      renderWindow('settings');
  });
}
