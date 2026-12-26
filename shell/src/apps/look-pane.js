/** When the desktop is dark, wallpapers that change, and the screen saver. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import { thumbnail } from '../art/wallpapers.js';
import { sunTimes, wallpaperTimes } from '../data/look.js';
import { cornerActions } from '../shell/hot-corners.js';
import { initLockPicture, lockPictures, ownLockPicture } from '../shell/lock-picture.js';
import { saverArt, savers } from '../shell/saver.js';
import { attempt } from '../shell/device.js';
import { renderWindow } from '../shell/windows.js';
import { chooseAnything, chooseFile } from './file-dialog.js';
import { button, group, heading, intro, row, select, timeField, toggle } from './settings-rows.js';

const clock = (date) => date.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });

function sunRow() {
  const place = prefs.weatherPlace;
  if (!place)
    return row(
      'Your city',
      button('window:open', 'weather', 'Choose in Weather…'),
      'Until then, it is dark from 7 PM to 6 AM',
    );
  const { rise, set, never } = sunTimes(new Date(), place);
  const text = never
    ? `The sun does not ${never === 'up' ? 'set' : 'rise'} today`
    : `Sunset at ${clock(set)}, sunrise at ${clock(rise)}`;
  return row('Your city', `<span class="value">${esc(place.name)}</span>`, text);
}

/** Below the themes, when "Auto" is chosen. A browser follows the computer it runs on. */
export const themeTimes = () =>
  !system || prefs.theme !== 'auto'
    ? ''
    : group(
        select('lookWhen', 'Dark', [
          ['evening', 'From 7 PM to 6 AM'],
          ['sun', 'From sunset to sunrise'],
          ['own', 'At custom times'],
        ]),
        ...(prefs.lookWhen === 'own'
          ? [timeField('lookFrom', 'From'), timeField('lookTo', 'To')]
          : []),
        ...(prefs.lookWhen === 'sun' ? [sunRow()] : []),
      );

export const wallpaperChange = () => {
  const from = prefs.wallpaperFrom;
  return (
    heading('Change automatically') +
    group(
      select('wallpaperEvery', 'New wallpaper', wallpaperTimes),
      ...(Number(prefs.wallpaperEvery)
        ? [
            row(
              'From',
              `<span class="value">${from === 'all' ? 'Universal OS' : esc(from || 'Home')}</span>${from === 'all' ? '' : button('wallpaper:from', 'all', 'Use the Default')}${system ? button('wallpaper:from', '', 'Choose Folder…') : ''}`,
              from === 'all' ? '' : 'Including subfolders',
            ),
            row('Next one now', button('wallpaper:next', '', 'Change')),
          ]
        : []),
    )
  );
};

const minutes = [2, 5, 10, 20, 30].map((count) => [count, `After ${count} minutes`]);
const cornerNow = () =>
  Object.keys(prefs).find((key) => key.startsWith('corner') && prefs[key] === 'saver');

function saverNote() {
  const off = Number(prefs.screenOff);
  const after = Number(prefs.saverAfter);
  if (after && off && off <= after)
    return `The display turns off after ${off} minutes, so the screen saver never appears. You can change that in Power & Lock.`;
  if (cornerNow()) return '';
  return `A corner of the screen can start it too: “${cornerActions.saver.name}” in Desktop & Dock.`;
}

export const saverPane = () =>
  intro('saver', 'What the screen shows when no one is using the computer.') +
  `<div class="picture-choice saver-choice">${Object.entries(savers)
    .map(
      ([id, { name }]) =>
        `<button ${on('pref:set', `saver=${id}`)} aria-pressed="${prefs.saver === id}">${saverArt(id)}<span>${name}</span></button>`,
    )
    .join('')}</div>` +
  group(
    select('saverAfter', 'Start', [['0', 'Never'], ...minutes]),
    ...(prefs.saver === 'clock' || prefs.saver === 'black'
      ? []
      : [toggle('saverClock', 'Show the clock')]),
    ...(installed ? [toggle('saverLocks', 'Ask for the password afterwards')] : []),
    row('Try it', button('saver:start', '', 'Start Now')),
  ) +
  (saverNote() ? `<p class="setting-note">${esc(saverNote())}</p>` : '');

/** The picture of the locked screen, for the pane of the wallpaper. */
export function lockPictureRows() {
  const id = prefs.lockWallpaper;
  const small = id === 'own' ? ownLockPicture() : thumbnail(id || prefs.wallpaper, isDark());
  return (
    heading('Locked screen') +
    `<div class="wallpaper-now">${small ? `<img class="${id ? '' : 'blurred'}" src="${small}" alt="">` : ''}<div>${group(
      select('lockWallpaper', 'Picture', lockPictures()),
      ...(system
        ? [row('From your files', button('lock:picture', '', 'Choose Picture…'), 'A copy is kept')]
        : []),
    )}</div></div>`
  );
}

/** What can be read on the locked screen. Only there is a lock with a password. */
export const lockNoteRow = () =>
  installed
    ? row(
        'Message on the lock',
        `<input class="setting-field" data-look="lockNote" value="${esc(prefs.lockNote)}" placeholder="None" maxlength="120" dir="auto" autocomplete="off" aria-label="Message on the lock">`,
        'Everyone can read it, for example whom to call',
      )
    : '';

export function initLookPane() {
  initLockPicture(() => chooseFile('Pictures'));
  registerActions({
    'wallpaper:from': async (from) => {
      const folder = from || (await chooseAnything('Pictures'));
      if (folder == null) return;
      // A picture that was chosen stands for its folder.
      const isFile = /\.[A-Za-z0-9]{2,5}$/.test(folder);
      setPref('wallpaperFrom', isFile ? folder.split('/').slice(0, -1).join('/') : folder);
      renderWindow('settings');
    },
  });
  document.addEventListener('change', ({ target }) => {
    const { look } = target.dataset;
    if (look && (target.value || look === 'lockNote')) setPref(look, target.value.trim());
  });
  onPrefChange((key, value) => {
    if (key === 'lockNote') attempt('The message was not saved', 'session.note', value);
  });
  // The file is made again when it got lost.
  if (installed && prefs.lockNote) call('session.note', prefs.lockNote).catch(() => {});
}
