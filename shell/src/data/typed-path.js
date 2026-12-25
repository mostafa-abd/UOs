/** Paths as people write them, "~/Documents", and as the shell keeps them, "Documents". */
import { diskAt, diskPath, listDisks } from './disks.js';
import { homePath } from './home-files.js';

const under = (path, top) => path === top || path.startsWith(`${top}/`);
const tidy = (path) => path.replace(/\/{2,}/g, '/').replace(/(.)\/$/, '$1');

/** "a/./b/../c" without its steps. More steps up than there are folders lead to the top. */
function steps(path) {
  const top = /^\/disk:\d+/.exec(path)?.[0] ?? '';
  const way = [];
  for (const part of path.slice(top.length).split('/')) {
    if (part === '..') way.pop();
    else if (part && part !== '.') way.push(part);
  }
  return [top, ...way].filter(Boolean).join('/');
}

/** A server, such as smb://server/films, or \\server\films as Windows writes it. */
export const pageAddress = (text) =>
  /^((smb|cifs|sftp|ssh|ftps?|davs?|webdavs?):\/\/|\\\\)[^\s\\]/i.test(text.trim());

/**
 * The path of what was typed, or null when it lies outside of what Files shows. A name without a
 * beginning counts from the open folder `base`. The last letters stay, also a slash.
 */
export function typedPath(text, base = '') {
  const typed = text
    .trim()
    .replace(/^"(.*)"$/, '$1')
    .replace(/^file:\/\//, '');
  const end = /[^/]\/$/.test(typed) ? '/' : '';
  if (typed === '~' || typed === '~/') return '';
  if (typed.startsWith('~/')) return steps(typed.slice(2)) + end;
  if (typed.startsWith('/disk:')) return diskAt(typed) ? steps(typed) + end : null;
  if (!typed.startsWith('/')) return steps(`${base}/${typed}`) + end;
  const path = tidy(typed);
  const home = homePath();
  if (home && under(path, home)) return steps(path.slice(home.length)) + end;
  const disk = listDisks().find(({ root }) => root && under(path, root.replace(/\/$/, '')));
  if (!disk) return null;
  return steps(diskPath(disk.id) + path.slice(disk.root.replace(/\/$/, '').length)) + end;
}

/** How a path is shown and copied. On a disk it is the real one, which other programs know. */
export function writtenPath(path) {
  const disk = diskAt(path);
  if (!disk) return path ? `~/${path}` : '~';
  const rest = path.slice(diskPath(disk.id).length);
  return disk.root ? disk.root.replace(/\/$/, '') + rest : `${disk.name}${rest}`;
}
/** The whole path, for another program. */
export const fullPath = (path) => {
  const written = writtenPath(path);
  return homePath() ? written.replace(/^~/, () => homePath()) : written;
};
