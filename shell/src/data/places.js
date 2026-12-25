/**
 * Where each kind of thing is kept: pictures of the screen, what the camera took, what the phone
 * sent. Each kind has a folder of its own, and the user can choose another one. The computer makes
 * the folders and puts the files there, see system/src/save_places.rs.
 */
import { prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';

/** Kind → its name, the symbol on its folder, and the folder it has without a choice. */
export const kinds = {
  screenshots: { name: 'Screenshots', mark: 'area', usual: 'Pictures/Screenshots' },
  recordings: { name: 'Screen recordings', mark: 'screenFilm', usual: 'Videos/Screen Recordings' },
  photos: { name: 'Photos of the camera', mark: 'camera', usual: 'Pictures/Camera' },
  films: { name: 'Videos of the camera', mark: 'videoCamera', usual: 'Videos/Camera' },
  voice: { name: 'Voice recordings', mark: 'mic', usual: 'Music/Voice Recordings' },
  scans: { name: 'Scans', mark: 'scan', usual: 'Documents/Scans' },
  phonePictures: { name: 'Pictures', mark: 'phone', usual: 'Pictures/Phone' },
  phone: { name: 'Other files', mark: 'phone', usual: 'Downloads/Phone' },
  mail: { name: 'Files from Mail', usual: 'Downloads' },
  documents: { name: 'New documents', usual: 'Documents' },
};

/** What the computer said last, by kind: { path, usual, there }. */
let known = null;

export const usualPlace = (kind) => known?.[kind]?.usual ?? kinds[kind].usual;
/** The folder of a kind, from the home folder on. */
export const placeOfKind = (kind) =>
  known?.[kind]?.path ?? prefs.savePlaces[kind] ?? usualPlace(kind);
/** Whether the folder is there already. It is made when the first thing comes. */
export const isMade = (kind) => known?.[kind]?.there ?? false;

/** "Pictures/Screenshots" as people read it. */
export const placeName = (path) => path.split('/').join(' › ');

/** The symbol on the folder of a kind, or null for every other folder. */
export function markOfPath(path) {
  if (!path) return null;
  const kind = Object.keys(kinds).find((id) => kinds[id].mark && placeOfKind(id) === path);
  // A folder that the user has for other things stays plain.
  return kind && placeOfKind(kind) === usualPlace(kind) ? kinds[kind].mark : null;
}

const send = async () => {
  if (system) known = await call('places.set', prefs.savePlaces);
};

/** Keeps a kind in another folder, or in its usual one again when there is no path. */
export async function choosePlace(kind, path) {
  const others = { ...prefs.savePlaces };
  delete others[kind];
  setPref('savePlaces', path && path !== usualPlace(kind) ? { ...others, [kind]: path } : others);
  await send();
}

/** Asks again which folders are there. */
export const lookAtPlaces = async () => system && (known = await call('places.list'));

/**
 * Before there were folders for each kind, everything went to the desktop, and one setting could
 * change that. What was certainly chosen stays. `asks` says that the desktop could have been a
 * choice too, or only how it was at the beginning.
 */
export function fromOldSetting({ captureTo, savePlaces }) {
  if (captureTo === 'documents') {
    const chosen = { screenshots: 'Documents', recordings: 'Documents', ...savePlaces };
    return { captureTo: 'folder', savePlaces: chosen, asks: false };
  }
  if (!['desktop', 'pictures'].includes(captureTo)) return null;
  return { captureTo: 'folder', savePlaces, asks: captureTo === 'desktop' };
}

/** Tells the computer the choices. Answers true when the user should hear of the new folders. */
export async function startPlaces() {
  const next = fromOldSetting(prefs);
  if (next) {
    prefs.savePlaces = next.savePlaces;
    setPref('captureTo', next.captureTo);
  }
  await send();
  return Boolean(next?.asks);
}
