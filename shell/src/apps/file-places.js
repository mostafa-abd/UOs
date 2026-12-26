/** Recents, and what the window of Files looks up when it was drawn: sizes, dates and pictures. */
import { $ } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { followHistory, loadHistory, recentPaths } from '../data/file-history.js';
import { onFolderSize, wantSizes } from '../data/folder-sizes.js';
import {
  addPlace,
  fillPlace,
  folders,
  isListing,
  onFileMove,
  refreshFolders,
} from '../data/folders.js';
import { onFreeSpace } from '../data/free-space.js';
import { followLook, lookFor } from './file-looks.js';

let redraw = () => {};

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
    empty: 'Files that you open are listed here',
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
const lastColumns = new WeakMap();
/** In columns, the newest one and what is known about the chosen file come into view. */
function showLastColumn(element) {
  const columns = $(':is(.file-pane.front, .body) .file-columns', element);
  const now = columns && `${columns.children.length} ${$('.selected', columns)?.dataset.ref}`;
  if (!columns || now === lastColumns.get(element)) return;
  lastColumns.set(element, now);
  columns.scrollLeft = columns.scrollWidth;
}

export function afterDrawing(element, place) {
  const look = lookFor(place);
  if (look.view === 'columns') requestAnimationFrame(() => showLastColumn(element));
  if (['recents', 'start'].includes(place)) fillSamples();
  if (usesHistory(look)) loadHistory().then((isNew) => isNew && redraw());
  const needsSizes = look.sizes || look.sort === 'size' || look.group === 'size';
  if (look.view === 'list' && look.sizes && needsSizes) wantSizes(folders[place].items);
}

/** `redraw()` shows the windows again. */
export function initPlaces(hooks) {
  ({ redraw } = hooks);
  addRecents();
  onFolderSize(redraw);
  onFreeSpace(redraw);
  onFileMove((from, to) => {
    followLook(from, to);
    followHistory(from, to);
  });
}
