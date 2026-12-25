/** What stands in the middle of Quick Look, for each kind of file. */
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { findItem, textOf, titleOf } from '../data/folders.js';
import { sayDate } from '../data/file-order.js';
import { glance, glanceOf } from '../data/glances.js';
import { formatBytes } from '../data/home-files.js';
import { sizeOfFolder, wantSizes } from '../data/folder-sizes.js';
import { askThumb } from '../data/thumbs.js';
import { countItems, kindOf, largePreview, smallPicture } from './previews.js';

/** Pictures that the browser cannot draw itself. The computer has a smaller one of them. */
const FOREIGN = /\.(tiff?|heic|heif|psd|jxl|jp2|tga)$/i;
/** Files with pictures or films that turned out to be unreadable here. */
const failed = new Set();
/** Large pictures by path, or null when there is none. */
const larger = new Map();
const MOST_PAGES = 400;
const MOST_NAMES = 200;

const wait = (text = 'Reading…') =>
  `<div class="look-wait"><i class="look-ring"></i><p>${text}</p></div>`;

const date = (time) => (time ? sayDate(time, new Date(), true) : '');

/** A large picture of the file beside what is known about it. */
function plain(item, note = '') {
  const isFolder = item.kind === 'folder';
  const size = isFolder ? sizeOfFolder(item) : item.bytes;
  const facts = [
    isFolder && item.target ? countItems(item.target) : '',
    size == null ? (isFolder && item.path ? 'Counting…' : '') : formatBytes(size),
  ].filter(Boolean);
  const changed = date(item.modified ?? item.created);
  const picture = larger.get(item.path);
  const art = picture ? `<img class="look-page" src="${esc(picture)}" alt="">` : smallPicture(item);
  return `<div class="plain">${art}<div><h2 dir="auto">${esc(titleOf(item))}</h2><p>${kindOf(item)}${facts.length ? `<br>${facts.join(' · ')}` : ''}${changed ? `<br>Changed ${changed[0].toLowerCase()}${changed.slice(1)}` : ''}</p>${note ? `<p class="look-note">${esc(note)}</p>` : ''}</div></div>`;
}

/** Asks for the large picture of a file and draws again when it is there. */
function wantPicture(item, redraw) {
  if (larger.has(item.path)) return;
  larger.set(item.path, null);
  askThumb(item, true).then((address) => {
    if (!address) return;
    larger.set(item.path, address);
    redraw();
  });
}

const ways = {
  pages: ({ pages, shape, pictures }) =>
    `<div class="look-pages" style="--shape:${shape}">${Array.from(
      { length: Math.min(pages, MOST_PAGES) },
      (_, i) => {
        const address = pictures.get(i + 1);
        return `<figure data-page="${i + 1}">${address ? `<img src="${esc(address)}" alt="Page ${i + 1}">` : ''}</figure>`;
      },
    ).join(
      '',
    )}${pages > MOST_PAGES ? `<p>${pages - MOST_PAGES} more pages. Open the file to see them.</p>` : ''}</div>`,
  words: ({ text, more }) =>
    `<div class="sheet look-words" dir="auto">${text
      .split('\n')
      .map((words) => `<p dir="auto">${esc(words) || '&nbsp;'}</p>`)
      .join(
        '',
      )}<small>${more ? 'This is the beginning. ' : ''}Quick Look shows the words. Open the file to see its pages.</small></div>`,
  font: ({ family }) =>
    `<div class="sheet look-font" style="font-family:'${family}'"><h2>Aa</h2><p>ABCDEFGHIJKLM<br>NOPQRSTUVWXYZ<br>abcdefghijklm<br>nopqrstuvwxyz<br>1234567890</p><p dir="rtl">أبجد هوز حطي كلمن</p>${[
      14, 20, 28, 40,
    ]
      .map(
        (size) =>
          `<p class="look-line" style="font-size:${size}px">The quick brown fox jumps over the lazy dog</p>`,
      )
      .join('')}</div>`,
  inside: ({ items, files, size, packed }) =>
    `<div class="look-inside"><header><b>${files} file${files === 1 ? '' : 's'}</b><span>${formatBytes(packed)}, and ${formatBytes(size)} when it is opened</span></header>${items
      .slice(0, MOST_NAMES)
      .map(
        (one) =>
          `<div>${symbol(one.kind === 'folder' ? 'folder' : 'list')}<span dir="auto">${esc(one.name)}</span><small>${one.kind === 'folder' ? '' : formatBytes(one.bytes)}</small></div>`,
      )
      .join(
        '',
      )}${items.length > MOST_NAMES ? `<p>and ${items.length - MOST_NAMES} more</p>` : ''}</div>`,
};

/** The markup for a file, and the shape that the panel takes for it. */
export function bodyOf(item, redraw) {
  const { kind, path } = item;
  if (kind === 'folder') {
    if (item.path) wantSizes([item]);
    return { shape: 'facts', html: plain(item) };
  }
  const isPhoto = kind === 'picture' || FOREIGN.test(item.name);
  if (path && (failed.has(path) || FOREIGN.test(item.name))) {
    wantPicture(item, redraw);
    const note = failed.has(path) ? 'This kind cannot play here. Open it to see it.' : '';
    if (isPhoto && larger.get(path))
      return {
        shape: 'picture',
        html: `<img class="photo" src="${esc(larger.get(path))}" alt="${esc(item.name)}">`,
      };
    return { shape: 'facts', html: plain(item, isPhoto ? '' : note) };
  }
  const way = glanceOf(item);
  if (way) {
    const about = glance(item, redraw);
    if (!about) return { shape: way === 'inside' ? 'names' : 'paper', html: wait() };
    if (!about.problem)
      return { shape: way === 'inside' ? 'names' : 'paper', html: ways[way](about) };
    wantPicture(item, redraw);
    return { shape: 'facts', html: plain(item, about.problem) };
  }
  if (['picture', 'video', 'audio', 'text'].includes(kind) || item.text || item.table || item.video)
    return {
      shape:
        kind === 'picture'
          ? 'picture'
          : kind === 'text' || item.text || item.table
            ? 'paper'
            : kind === 'audio'
              ? 'facts'
              : 'film',
      html: kind === 'text' && path && textOf(item) == null ? wait() : largePreview(item),
    };
  if (path) wantPicture(item, redraw);
  return { shape: 'facts', html: plain(item) };
}

/** A picture or a film that the browser cannot read is shown in another way from now on. */
export function noteFailure(ref) {
  const item = findItem(ref);
  if (!item?.path || failed.has(item.path)) return false;
  failed.add(item.path);
  return true;
}

export function forgetBodies() {
  larger.clear();
  failed.clear();
}

/** Several files at once, as small pictures. One click shows one of them. */
export const sheetOf = (refs, current) =>
  `<div class="look-sheet">${refs
    .map((ref) => {
      const item = findItem(ref);
      return item
        ? `<button ${on('look:pick', ref)} ${ref === current ? 'aria-current="true"' : ''}><i>${smallPicture(item)}</i><span dir="auto">${esc(titleOf(item))}</span></button>`
        : '';
    })
    .join('')}</div>`;
