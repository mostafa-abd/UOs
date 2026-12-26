/**
 * Apps with a password, as the bridge knows them, see system/src/app_lock.rs. One password is for
 * all of them. Apps have the names of the stores there, such as "linux-org.gimp.GIMP".
 */
import { call, system } from '../core/system.js';
import { flathubId, shellId, storeId } from './store-ids.js';

/** Why an app did not start. The error has the name of the app in its `details`. */
export const APP_CLOSED = 'This app is locked. Unlock it with its password first';

/** When a locked app asks again. All of them also ask after the screen was locked. */
export const agains = [
  ['close', 'Every time it is opened'],
  ['5', 'After 5 minutes in the background'],
  ['15', 'After 15 minutes in the background'],
  ['lock', 'Only after the screen was locked'],
];

const none = { set: false, again: 'close', apps: [] };
let state = none;
/** False in the first moment after the start, before the computer has said what is locked. */
let known = !system;
export const locksAreKnown = () => known;
const listeners = [];
export const appLocks = () => state;
export const onAppLocksChange = (listener) => listeners.push(listener);

export async function loadAppLocks() {
  if (!system) return;
  setAppLocks(await call('applock.list').catch(() => state));
}

export function setAppLocks(next) {
  if (known && JSON.stringify(next) === JSON.stringify(state)) return;
  known = true;
  state = next;
  listeners.forEach((listener) => listener());
}

const find = (id) => state.apps.find((app) => app.id === storeId(id));
export const hasAppLock = (id) => Boolean(find(id));
/** True while an app wants its password. */
export const isAppLocked = (id) => find(id)?.open === false;
/** Names in the shell of the locked apps that are open now. */
export const unlockedApps = () =>
  state.apps.filter(({ open }) => open).map(({ id }) => shellId(id));
export const awayMinutes = () => (Number(state.again) > 0 ? Number(state.again) : null);

/** They are the way to everything else, and to the place where a password is taken away. */
const OPEN = ['files', 'settings', 'apps', 'about', 'setup', 'info'];
export const canLockApp = (id) => Boolean(id) && !OPEN.includes(id);

/** Editors of code keep a second folder in its usual place, so theirs cannot be encrypted. */
const TWO_PLACES = /^com\.(visualstudio\.code|vscodium\.codium)/;
/** Only an app from Flathub has all of its data in one place of its own. */
export const canEncryptApp = (id) => Boolean(flathubId(id)) && !TWO_PLACES.test(flathubId(id));

/** What the password of an app protects, in one line. */
export const protectionOf = (id) =>
  find(id)?.data
    ? 'Asks before it opens. Its data is encrypted'
    : 'Asks before it opens. Its files are not encrypted';

/**
 * What a message of a locked app shows. The app itself is no secret. `within` is the app that shows
 * its messages too, such as Messages for a chat.
 */
export const veiled = (notice) =>
  isAppLocked(notice.app) || (notice.within && isAppLocked(notice.within))
    ? {
        ...notice,
        title: notice.appName,
        text: 'Locked. Open the app to read this.',
        actions: [],
        dots: null,
      }
    : notice;
