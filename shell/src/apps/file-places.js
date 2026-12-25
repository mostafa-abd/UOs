/** Recents, and what the window of Files looks up when it was drawn: sizes, dates and pictures. */
import { registerActions } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { followHistory, loadHistory, recentPaths } from '../data/file-history.js';
import { onFolderSize, wantSizes } from '../data/folder-sizes.js';
import {
  addPlace,
  fillPlace,
  folderPath,
  folders,
  isListing,
  onFileMove,
  refreshFolders,
} from '../data/folders.js';
import { onFreeSpace } from '../data/free-space.js';
import { fullPath } from '../data/typed-path.js';
import { notify } from '../shell/notifications.js';
import { followLook, lookFor } from './file-looks.js';

let redraw = () => {};
let current = () => 'home';

/** The real files are looked up by the paths in the list. Samples remember when they were opened. */
function addRecents() {
  const read = async () => {
    await loadHistory(true);
    const paths = recentPaths();
    if (folders.recents) folders.recents.paths = paths;
    return paths.length ? call('files.about', paths) : [];
  };
  const about = { name: 'Recents', mark: 'clock', look: 'recents' };
  addPlace('recents', {
    ...about,
    empty: 'Files that you open come here',
    ...(system && { read }),
  });
}

/** Reads again which files were opened last. */
export const readRecents = async () => (system ? refreshFolders('recents') : fillSamples());

function fillSamples() {
  if (system) return;
  const ids = Object.keys(folders).filter((id) => !isListing(id) && id !== 'applications');
  const items = ids.flatMap((id) => folders[id].items);
  fillPlace(
    'recents',
    items.filter((item) => item.opened).sort((a, b) => b.opened - a.opened),
  );
}

/** Whether the look of a folder asks when its files were opened. */
const usesHistory = ({ sort, group, view, columns }) =>
  sort === 'opened' || group === 'opened' || (view === 'list' && columns.includes('opened'));

/** Runs each time that the window was drawn. */
let lastColumns = '';
/** In columns, the newest one and what is known about the chosen file come into view. */
function showLastColumn() {
  const columns = $(':is(.file-pane.front, .body) .file-columns');
  const now = columns && `${columns.children.length} ${$('.selected', columns)?.dataset.ref}`;
  if (!columns || now === lastColumns) return;
  lastColumns = now;
  columns.scrollLeft = columns.scrollWidth;
}

export function afterDrawing() {
  const place = current();
  const look = lookFor(place);
  if (look.view === 'columns') requestAnimationFrame(showLastColumn);
  if (place === 'recents') fillSamples();
  if (usesHistory(look)) loadHistory().then((isNew) => isNew && redraw());
  const needsSizes = look.sizes || look.sort === 'size' || look.group === 'size';
  if (look.view === 'list' && look.sizes && needsSizes) wantSizes(folders[place].items);
}

export async function copyPath(path) {
  const full = fullPath(path);
  try {
    await navigator.clipboard.writeText(full);
    notify('files', 'The path was copied', full);
  } catch {
    notify('files', 'The path could not be copied', full);
  }
}

/** `current()` is the open folder and `redraw()` shows the window again. */
export function initPlaces(hooks) {
  ({ redraw, current } = hooks);
  addRecents();
  onFolderSize(redraw);
  onFreeSpace(redraw);
  onFileMove((from, to) => {
    followLook(from, to);
    followHistory(from, to);
  });
  registerActions({
    'files:copy-path': (place) => copyPath(folderPath(place)),
  });
}
