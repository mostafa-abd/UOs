/** Apps with a heart. They are kept with their name and picture, so the list needs no network. */
import { prefs, setPref } from '../core/prefs.js';
import { findApp } from './catalog.js';
import { systemApps } from './system-apps.js';

export const isFavourite = (id) => Object.hasOwn(prefs.favourites, id);

/** The newest heart comes first. */
export const favourites = () => Object.keys(prefs.favourites).reverse();

export function toggleFavourite(id) {
  const { [id]: old, ...rest } = prefs.favourites;
  const app = findApp(id);
  if (!old && !app && !systemApps[id]) return;
  setPref('favourites', old ? rest : { ...rest, [id]: app ?? { id } });
}
