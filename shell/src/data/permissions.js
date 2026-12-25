/** What an app may do, in words, with the switch that each right has. See system/src/app_rights.rs. */
import { prefs } from '../core/prefs.js';
import { appName } from './apps.js';
import { androidId, flathubId, isWebApp, isWindowsProgram, storeId } from './store-ids.js';

/** How the computer knows an app: [kind, id], or null for the apps of the desktop itself. */
export function ownerOf(id) {
  if (flathubId(id)) return ['linux', flathubId(id)];
  if (androidId(id)) return ['android', androidId(id)];
  if (isWindowsProgram(id)) return ['windows', id];
  return isWebApp(id) ? ['web', storeId(id)] : null;
}

export const appsWithRights = () =>
  prefs.installed.filter(ownerOf).sort((a, b) => appName(a).localeCompare(appName(b)));

const places = {
  home: 'your whole home folder',
  host: 'all files of the computer',
  '~': 'your whole home folder',
  'host-os': 'the programs of the system',
  'host-etc': 'the settings of the system',
  'xdg-desktop': 'Desktop',
  'xdg-documents': 'Documents',
  'xdg-download': 'Downloads',
  'xdg-music': 'Music',
  'xdg-pictures': 'Pictures',
  'xdg-videos': 'Videos',
  'xdg-public-share': 'Public',
  'xdg-templates': 'Templates',
  '/media': 'USB sticks and other disks',
  '/run/media': 'USB sticks and other disks',
  '/mnt': 'other disks',
};

/** "Downloads, and Pictures to read only" */
export function placesText(list = []) {
  const words = list.map((place) => {
    const [path, way] = place.split(':');
    const [start, ...rest] = path.split('/');
    const name =
      places[path] ??
      (rest.length && start !== '~' && places[start]
        ? `${places[start]}/${rest.join('/')}`
        : path.replace(/^~\//, ''));
    return `${name}${way === 'ro' ? ' (only reading)' : ''}`;
  });
  const text = [...new Set(words)].join(', ');
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** [right, name, detail]. A right that an app never asked for is not in the answer, and not here. */
const switches = {
  network: ['Internet', 'Also your own network'],
  sound: ['Sound and microphone', 'Linux apps get both together'],
  files: ['Files', ''],
  devices: ['Cameras and other devices', 'Also game controllers and USB devices'],
  outside: [
    'Programs outside of its own space',
    'Some editors need it. With it, an app can do all that you can',
  ],
};

const questions = {
  camera: ['Camera', ''],
  microphone: ['Microphone', ''],
  location: ['Location', ''],
  notifications: ['Notifications', ''],
  background: ['Work without a window', 'And start together with the computer'],
};

/**
 * The rows for one app: { right, name, detail, isOn } for a switch, and { right, name, detail,
 * answer } for one that is asked: "ask", "yes" or "no".
 */
export function rowsOf(kind, rights) {
  const rows = Object.entries(switches)
    .filter(([right]) => typeof rights[right] === 'boolean')
    .map(([right, [name, detail]]) => ({
      right,
      name: kind === 'windows' && right === 'sound' ? 'Sound and microphone' : name,
      detail:
        right === 'files'
          ? placesText(rights.places)
          : kind === 'windows' && right === 'sound'
            ? ''
            : detail,
      isOn: rights[right],
    }));
  const asked = Object.entries(questions)
    // Messages of Linux apps have their switches in Notifications.
    .filter(([right]) => rights[right] && !(kind === 'linux' && right === 'notifications'))
    .map(([right, [name, detail]]) => ({ right, name, detail, answer: rights[right] }));
  return [...rows, ...asked];
}

/** What nobody has to switch, because it is so for every app of this kind. */
export const facts = {
  linux:
    'It has no way to ask where you are, and it is asked each time before it sees your screen.',
  web: 'It is a page in Brave. It sees only files that you give it, and it is asked each time before it sees your screen.',
  windows:
    'It sees only the files in its own space and those that you open with it. It has no camera.',
  android:
    'Android asks by itself when an app wants something for the first time, and keeps the answers. Apps see no files of yours.',
};

/* ---------- The camera and the microphone right now ---------- */

/** "GIMP and Brave use the camera" */
export function usesText(names, what) {
  if (!names.length) return '';
  const list = names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : names[0];
  return `${list} ${names.length > 1 ? 'use' : 'uses'} the ${what}`;
}
