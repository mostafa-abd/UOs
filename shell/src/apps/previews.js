/** Pictures of files, small as an icon and large as a preview. */
import { esc } from '../core/dom.js';
import { fileIcon, folderIcon } from '../art/icons.js';
import { thumbnail } from '../art/wallpapers.js';
import { iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { folders, tags } from '../data/folders.js';

export const kinds = {
  folder: 'Folder',
  installer: 'Windows app',
  picture: 'PNG image',
  file: 'Document',
  app: 'Application',
};

export function smallPicture(item) {
  if (item.kind === 'folder') return folderIcon(item.target);
  if (item.kind === 'app') return iconFor(item.target);
  if (item.kind === 'installer') return fileIcon('EXE', '#0a6ae0');
  if (item.kind === 'picture') return `<img src="${thumbnail(item.target)}" alt="">`;
  return fileIcon(item.label, item.color);
}

export const tagDot = (item) =>
  item.tag ? `<i class="tag" style="--color:${tags[item.tag][1]}"></i>` : '';

export const countItems = (place) => {
  const count = folders[place].items.length;
  return `${count} item${count === 1 ? '' : 's'}`;
};

export function largePreview(item) {
  if (item.kind === 'picture')
    return `<img class="photo" src="${thumbnail(item.target)}" alt="${esc(item.name)}">`;
  if (item.text) return `<div class="sheet">${esc(item.text)}</div>`;
  if (item.table)
    return `<div class="sheet"><table>${item.table.map((cells) => `<tr>${cells.map((cell) => `<td>${esc(cell)}</td>`).join('')}</tr>`).join('')}</table></div>`;
  if (item.video) return '<div class="video"><span></span><small>Sample video</small></div>';
  const art = item.kind === 'installer' ? iconFor(item.target) : smallPicture(item);
  const detail =
    item.kind === 'folder'
      ? countItems(item.target)
      : item.kind === 'app'
        ? 'Universal OS'
        : `${findApp(item.target).name} · ${item.size}`;
  return `<div class="plain">${art}<div><h2>${esc(item.name)}</h2><p>${kinds[item.kind]}<br>${detail}</p></div></div>`;
}
