/** Shows the pictures in the Pictures folder of the user. The samples are in photos.js. */
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { fileUrl, findHome } from '../data/home-files.js';
import { library } from '../data/library.js';
import { useAsWallpaper } from '../shell/appearance.js';
import { item } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { getActive, openWindow, renderWindow } from '../shell/windows.js';
import { printFile } from './print-dialog.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const day = (time) => new Date(time).toLocaleDateString('en-US', { dateStyle: 'full' });

/** Groups a list that is sorted by time into days: [['Monday, …', [photo, …]], …]. */
export function byDay(photos) {
  const days = [];
  for (const photo of photos) {
    const name = day(photo.modified);
    if (days.at(-1)?.[0] !== name) days.push([name, []]);
    days.at(-1)[1].push(photo);
  }
  return days;
}

export function homePhotos() {
  const state = { open: null, section: 'library' };
  const pictures = library('Pictures', 'picture', () => renderWindow('photos'));
  const favorites = () => prefs.favoritePhotos ?? [];
  const shown = () =>
    state.section === 'library'
      ? pictures.state.items
      : pictures.state.items.filter(({ path }) => favorites().includes(path));

  const picture = ({ path, name }) =>
    `<button ${on('photos:show', path)} aria-label="${esc(name)}"><img src="${esc(fileUrl(path))}" alt="" loading="lazy" decoding="async"></button>`;

  function grid() {
    const { loaded, error } = pictures.state;
    const photos = shown();
    if (photos.length)
      return byDay(photos)
        .map(
          ([name, list]) =>
            `<h3 class="photo-day">${name}</h3><div class="photo-grid">${list.map(picture).join('')}</div>`,
        )
        .join('');
    if (error) return `<p class="empty">${esc(error)}</p>`;
    if (!loaded) return '<p class="empty">Looking for pictures…</p>';
    if (state.section === 'favorites') return '<p class="empty">No favorites yet</p>';
    return `<div class="empty-library">${symbol('pictures', 1.4)}<h2>No Pictures Yet</h2><p>Put pictures into the Pictures folder and they show up here.</p><button class="text-button" ${on('files:go', 'pictures')}>Open the Pictures Folder</button></div>`;
  }

  function render() {
    pictures.need();
    const section = (id, name, icon) => ({
      action: 'photos:section',
      value: id,
      name,
      icon: symbol(icon),
      selected: id === state.section,
    });
    const sidebar = sidebarNav(
      navGroup('', [
        section('library', 'Library', 'pictures'),
        section('favorites', 'Favorites', 'star'),
      ]),
    );
    if (state.open) {
      const path = state.open;
      const name = path.slice(path.lastIndexOf('/') + 1);
      const list = shown();
      const at = list.findIndex((photo) => photo.path === path);
      return {
        className: 'photos',
        sidebar,
        title: esc(name),
        subtitle: at < 0 ? '' : day(list[at].modified),
        leading: toolGroup([
          { action: 'photos:show', label: 'All photos', icon: 'back' },
          { action: 'photos:step', value: '-1', label: 'Previous', icon: 'prev', disabled: at < 1 },
          {
            action: 'photos:step',
            value: '1',
            label: 'Next',
            icon: 'next',
            disabled: at < 0 || at === list.length - 1,
          },
        ]),
        tools:
          toolGroup([
            {
              action: 'photos:favorite',
              label: 'Favorite',
              icon: 'star',
              pressed: favorites().includes(path),
              disabled: at < 0,
            },
          ]) +
          `<button class="text-button" ${on('photos:wallpaper', path)}>Set as Wallpaper</button>`,
        body: `<div class="photo-view"><img src="${esc(fileUrl(path))}" alt="${esc(name)}"></div>`,
      };
    }
    const count = shown().length;
    return {
      className: 'photos',
      sidebar,
      title: state.section === 'library' ? 'Library' : 'Favorites',
      subtitle: pictures.state.loaded ? `${count} photo${count === 1 ? '' : 's'}` : '',
      body: grid(),
    };
  }

  function show(path) {
    state.open = path || null;
    openWindow('photos');
    renderWindow('photos');
  }

  function step(direction) {
    const list = shown();
    const at = list.findIndex(({ path }) => path === state.open);
    const next = at >= 0 && list[at + Number(direction)];
    if (next) show(next.path);
  }

  function favorite() {
    if (!state.open) return;
    const list = favorites();
    setPref(
      'favoritePhotos',
      list.includes(state.open)
        ? list.filter((path) => path !== state.open)
        : [...list, state.open],
    );
    renderWindow('photos');
  }

  pictures.follow();
  document.addEventListener('keydown', (event) => {
    if (getActive() !== 'photos' || !state.open || event.defaultPrevented) return;
    if (event.ctrlKey || event.altKey || event.metaKey || event.target.closest('input')) return;
    const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (direction) step(direction);
    else if (event.key === 'Escape') show(null);
    else return;
    event.preventDefault();
  });

  return {
    render,
    menus: () => ({
      File: item('Print…', 'photos:print', '', {
        keys: '⌘P',
        icon: 'printer',
        disabled: !state.open,
      }),
      beforeView: {
        Image: item(
          favorites().includes(state.open) ? 'Remove from Favorites' : 'Add to Favorites',
          'photos:favorite',
          '',
          { icon: 'star', disabled: !shown().some(({ path }) => path === state.open) },
        ),
      },
      View:
        item('Library', 'photos:section', 'library', { keys: '⌘1' }) +
        item('Favorites', 'photos:section', 'favorites', { keys: '⌘2' }),
    }),
    actions: {
      'photos:show': show,
      'photos:step': step,
      'photos:section': (id) => {
        Object.assign(state, { section: id, open: null });
        renderWindow('photos');
      },
      'photos:favorite': favorite,
      'photos:print': () =>
        state.open &&
        printFile('photos', {
          path: state.open,
          name: state.open.split('/').at(-1),
          kind: 'picture',
        }),
      'photos:wallpaper': (path) =>
        useAsWallpaper(path).catch(({ message }) => notify('photos', 'Wallpaper', message)),
      /** A picture from any folder, opened in Files. */
      'photos:open': (path) => findHome().then(() => show(path)),
      /** The disk with this path is leaving. */
      'photos:leave': (path) => {
        if (!state.open?.startsWith(`${path}/`)) return;
        state.open = null;
        renderWindow('photos');
      },
    },
  };
}
