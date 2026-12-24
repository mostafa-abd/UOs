/** Pictures of files, small as an icon and large as a preview. */
import { esc } from '../core/dom.js';
import { fileIcon, folderIcon } from '../art/icons.js';
import { thumbnail } from '../art/wallpapers.js';
import { iconFor } from '../data/apps.js';
import { isArchive } from '../data/archives.js';
import { findApp } from '../data/catalog.js';
import { diskOf, folders, isLoaded, tags, textOf } from '../data/folders.js';
import { endOf, fileUrl } from '../data/home-files.js';

const kinds = {
  folder: () => 'Folder',
  installer: (end) => (end === 'APK' ? 'Android app' : 'Windows app'),
  picture: (end) => `${end || 'PNG'} image`,
  audio: (end) => `${end} audio`,
  video: (end) => `${end} video`,
  text: (end) => (end && end !== 'TXT' ? `${end} text` : 'Plain text'),
  file: (end) =>
    end === 'PDF' ? 'PDF document' : isArchive(`.${end}`) ? `${end} archive` : 'Document',
  app: () => 'Application',
};

/** What a file is, in words. The end of its name is plain letters and digits. */
export const kindOf = (item) => kinds[item.kind](endOf(item.name));

/** Colors of file icons, by the end of the name or the kind. */
const colors = {
  PDF: '#d8352a',
  ODT: '#1c7fd6',
  DOC: '#1c7fd6',
  DOCX: '#1c7fd6',
  ODS: '#23803c',
  XLS: '#23803c',
  XLSX: '#23803c',
  ODP: '#d9681e',
  PPT: '#d9681e',
  PPTX: '#d9681e',
  ZIP: '#a07a1c',
  RAR: '#a07a1c',
  '7Z': '#a07a1c',
  TAR: '#a07a1c',
  GZ: '#a07a1c',
  XZ: '#a07a1c',
  audio: '#e0304f',
  video: '#d9541e',
  text: '#6b6f78',
  file: '#6b6f78',
};

const marks = { music: 'note', videos: 'play' };
const plainFolder = /^folder-/;
/** The symbol of a folder that every user has, or of a disk. Other folders carry none. */
export function markOf(place) {
  if (!place || plainFolder.test(place)) return null;
  if (place.startsWith('disk-')) return diskOf(place)?.disc ? 'disc' : 'disk';
  return marks[place] ?? place;
}

const isApk = ({ name }) => endOf(name) === 'APK';

export function smallPicture(item) {
  if (item.kind === 'folder') return folderIcon(markOf(item.target));
  if (item.kind === 'app') return iconFor(item.target);
  if (item.kind === 'installer')
    return isApk(item) ? fileIcon('APK', '#2f9e62') : fileIcon('EXE', '#0a6ae0');
  if (item.kind === 'picture')
    return item.path
      ? `<img src="${esc(fileUrl(item.path))}" alt="" loading="lazy" decoding="async">`
      : `<img src="${thumbnail(item.target)}" alt="">`;
  const label = item.label || (item.kind === 'text' ? 'TXT' : '');
  return fileIcon(label.slice(0, 4), item.color ?? colors[label] ?? colors[item.kind]);
}

export const tagDot = (item) =>
  tags[item.tag] ? `<i class="tag" style="--color:${tags[item.tag][1]}"></i>` : '';

export const countItems = (place) => {
  if (!place || !isLoaded(place)) return '--';
  const count = folders[place].items.length;
  return `${count} item${count === 1 ? '' : 's'}`;
};

const THROUGH_WINE = 'Runs through Wine, in a space of its own. Not every program works.';
const IN_ANDROID = 'Runs in the Android space of this computer. Not every app works.';

function detailOf(item) {
  if (item.kind === 'folder') return countItems(item.target);
  if (item.kind === 'app') return 'Universal OS';
  if (item.kind !== 'installer') return item.size;
  return item.path
    ? `${item.size}<br>${isApk(item) ? IN_ANDROID : THROUGH_WINE}`
    : `${findApp(item.target).name} · ${item.size}`;
}

export function largePreview(item) {
  if (item.kind === 'picture') {
    const source = item.path ? esc(fileUrl(item.path)) : thumbnail(item.target);
    return `<img class="photo" src="${source}" alt="${esc(item.name)}">`;
  }
  if (item.kind === 'video')
    return `<video class="photo" src="${esc(fileUrl(item.path))}" controls preload="metadata"></video>`;
  if (item.kind === 'audio')
    return `<div class="plain">${smallPicture(item)}<div><h2>${esc(item.name)}</h2><p>${kindOf(item)}<br>${item.size}</p><audio src="${esc(fileUrl(item.path))}" controls preload="metadata"></audio></div></div>`;
  if (item.kind === 'text' || item.text)
    return `<div class="sheet ${item.path ? 'raw' : ''}">${esc(textOf(item) ?? 'Reading…')}</div>`;
  if (item.table)
    return `<div class="sheet"><table>${item.table.map((cells) => `<tr>${cells.map((cell) => `<td>${esc(cell)}</td>`).join('')}</tr>`).join('')}</table></div>`;
  if (item.video) return '<div class="video"><span></span><small>Sample video</small></div>';
  const art = item.kind === 'installer' && !item.path ? iconFor(item.target) : smallPicture(item);
  return `<div class="plain">${art}<div><h2>${esc(item.name)}</h2><p>${kindOf(item)}<br>${detailOf(item)}</p></div></div>`;
}
