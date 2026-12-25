/**
 * Looks for files, in the home folder and on disks. The computer walks through the folders, see
 * system/src/search, and tells what it finds while it goes on. There is no index.
 */
import { call, onSystem, system } from '../core/system.js';
import { familyOf } from './file-families.js';
import { folderPath, folders, isListing } from './folders.js';
import { fits, rankOf } from './searches.js';

let nextId = Math.floor(Math.random() * 1e6) + 1;
/** Running searches by their number. */
const running = new Map();

onSystem('search', ({ id, items = [], end, more }) => {
  const search = running.get(id);
  if (!search) return;
  search.items.push(...items);
  if (end) running.delete(id);
  search.tell({ items: search.items, isDone: Boolean(end), more: Boolean(more) });
});

function findSamples(spec, tell) {
  const items = Object.keys(folders)
    .filter((id) => !isListing(id) && !['trash', 'applications'].includes(id))
    .filter((id) => {
      if (spec.in === null) return true;
      const path = folderPath(id);
      return !spec.in || path === spec.in || path.startsWith(`${spec.in}/`);
    })
    .flatMap((id) => folders[id].items)
    .filter(({ alias }) => !alias)
    .filter((item) => {
      const text = item.text ?? item.table?.flat().join(' ') ?? '';
      return fits(item, spec, { family: familyOf(item), text });
    });
  setTimeout(() => tell({ items, isDone: true, more: false }));
}

/**
 * Starts a search. `tell({ items, isDone, more })` hears all that was found so far, best names
 * first. Returns a function that stops it.
 */
export function findFiles(spec, tell, most = 2000) {
  const ordered = (news) => {
    const ranked = news.items.map((item) => [rankOf(item.name, spec.words), item]);
    tell({ ...news, items: ranked.sort((a, b) => a[0] - b[0]).map(([, item]) => item) });
  };
  if (!system) {
    let isWanted = true;
    findSamples(spec, (news) => isWanted && ordered(news));
    return () => (isWanted = false);
  }
  const id = nextId++;
  running.set(id, { items: [], tell: ordered });
  call('search.start', id, { ...spec, most }).catch(({ message }) => {
    if (running.delete(id)) tell({ items: [], isDone: true, more: false, problem: message });
  });
  return () => running.delete(id) && call('search.stop', id).catch(() => {});
}
