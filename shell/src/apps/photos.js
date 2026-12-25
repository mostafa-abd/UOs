import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { thumbnail, wallpapers } from '../art/wallpapers.js';
import { item } from '../shell/menu.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { homePhotos } from './home-photos.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const state = { open: null, favorites: [], section: 'library' };
const all = Object.keys(wallpapers).flatMap((id) => [
  { id, dark: false },
  { id, dark: true },
]);
const keyOf = ({ id, dark }) => `${id}${dark ? ':dark' : ''}`;
const fromKey = (key) => all.find((photo) => keyOf(photo) === key);

function render() {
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
    const photo = fromKey(state.open);
    return {
      className: 'photos',
      sidebar,
      title: wallpapers[photo.id].name,
      subtitle: photo.dark ? 'Night' : 'Day',
      leading: toolGroup([{ action: 'photos:show', label: 'Back', icon: 'back', way: 'back' }]),
      tools:
        toolGroup([
          {
            action: 'photos:favorite',
            value: state.open,
            label: 'Favorite',
            icon: 'star',
            pressed: state.favorites.includes(state.open),
          },
        ]) +
        `<button class="text-button" ${on('photos:wallpaper', photo.id)}>Set as Wallpaper</button>`,
      body: `<div class="photo-view"><img src="${thumbnail(photo.id, photo.dark)}" alt="${wallpapers[photo.id].name}"></div>`,
    };
  }
  const shown = all.filter(
    (photo) => state.section === 'library' || state.favorites.includes(keyOf(photo)),
  );
  return {
    className: 'photos',
    sidebar,
    title: state.section === 'library' ? 'Library' : 'Favorites',
    subtitle: `${shown.length} ${shown.length === 1 ? 'photo' : 'photos'}`,
    body: shown.length
      ? `<div class="photo-grid">${shown.map((photo) => `<button ${on('photos:show', keyOf(photo))} aria-label="${wallpapers[photo.id].name}"><img src="${thumbnail(photo.id, photo.dark)}" alt=""></button>`).join('')}</div>`
      : '<p class="empty">No favorites yet</p>',
  };
}

const menus = () => ({
  beforeView: {
    Image:
      item(
        state.favorites.includes(state.open) ? 'Remove from Favorites' : 'Add to Favorites',
        'photos:favorite',
        state.open ?? '',
        { icon: 'star', disabled: !state.open },
      ) +
      item('Set as Wallpaper', 'photos:wallpaper', state.open ? fromKey(state.open).id : '', {
        disabled: !state.open,
      }),
  },
  View:
    item('Library', 'photos:section', 'library', { keys: '⌘1' }) +
    item('Favorites', 'photos:section', 'favorites', { keys: '⌘2' }),
});

const samples = {
  'photos:show': (key) => {
    state.open = key || null;
    openWindow('photos');
    renderWindow('photos');
  },
  'photos:section': (id) => {
    Object.assign(state, { section: id, open: null });
    renderWindow('photos');
  },
  'photos:favorite': (key) => {
    const { favorites } = state;
    state.favorites = favorites.includes(key)
      ? favorites.filter((k) => k !== key)
      : [...favorites, key];
    renderWindow('photos');
  },
  'photos:wallpaper': (id) => setPref('wallpaper', id),
};

/** On Universal OS itself, Photos shows the pictures of the user. */
const real = system && homePhotos();

export const photos = {
  render: real ? real.render : render,
  menus: real ? real.menus : menus,
  init: () => registerActions(real ? real.actions : samples),
};
