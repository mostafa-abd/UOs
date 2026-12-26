/** Which files each app reaches, in words. See system/src/app_files/. */

/** The folders with a switch of their own, as [word of the system, name]. */
export const folders = [
  ['pictures', 'Pictures'],
  ['documents', 'Documents'],
  ['downloads', 'Downloads'],
  ['desktop', 'Desktop'],
  ['music', 'Music'],
  ['videos', 'Videos'],
  ['disks', 'USB sticks and other disks'],
];

/** What somebody gets who first chooses "Only some folders". */
export const firstPlaces = ['pictures', 'documents', 'downloads'];

const names = new Map(folders);

/** "~/Work/Plans" becomes "Work/Plans". Not translated, as people gave these names. */
export const placeName = (place) => names.get(place) ?? place.replace(/^~\//, '');
export const isOwnFolder = (place) => !names.has(place);

export const ways = [
  ['all', 'All files'],
  ['some', 'Only some folders'],
  ['none', 'Only the files that you open with it'],
];

/** For the list: "Pictures, Documents". `t` puts our own words into another language. */
export function reachText({ reach, places = [] }, t = (text) => text) {
  if (reach === 'all') return t('All files');
  if (reach === 'none') return t('Only the files that you open with it');
  const some = places.map((place) => (isOwnFolder(place) ? placeName(place) : t(placeName(place))));
  return some.length > 3 ? t(`${some.slice(0, 2).join(', ')} and more`) : some.join(', ');
}

const isPicture = (place) => place === 'pictures' || place.startsWith('~/Pictures/');

export const seesPictures = ({ reach, places = [] }) =>
  reach === 'all' || (reach === 'some' && places.some(isPicture));

/** The same reach with or without Pictures. Of all files, the other folders are left. */
export function withPictures({ reach, places = [] }, on) {
  if (reach === 'all')
    return on
      ? { reach, places: [] }
      : { reach: 'some', places: [...names.keys()].filter((place) => !isPicture(place)) };
  const others = places.filter((place) => !isPicture(place));
  const next = on ? ['pictures', ...others] : others;
  return { reach: next.length ? 'some' : 'none', places: next };
}

/** One folder more or less. Without any folder there is only what is opened by hand. */
export function withPlace({ places = [] }, place, on) {
  const next = places.filter((other) => other !== place);
  if (on) next.push(place);
  return { reach: next.length ? 'some' : 'none', places: next };
}

/** For apps whose files are not chosen here. */
export const fixed = {
  web: 'It is a page in Brave, so it can only access files that you give it.',
  windows:
    'It can access the files in its own space, and those that you open with it. This applies to every Windows program.',
  android: 'Android apps have a space of their own and cannot access the files of this computer.',
};

export const kinds = {
  linux: 'Flathub',
  debian: 'Debian',
  appimage: 'AppImage',
  own: 'Added by hand',
  web: 'Web app',
  windows: 'Windows',
  android: 'Android',
};

/** For the demo in a browser. */
export const samples = {
  linux: {},
  programs: [
    { id: 'gimp.desktop', name: 'GIMP', made: 'debian', reach: 'all', places: [] },
    {
      id: 'reader.desktop',
      name: 'Book Reader',
      made: 'appimage',
      reach: 'some',
      places: ['documents', '~/Books'],
    },
  ],
};
