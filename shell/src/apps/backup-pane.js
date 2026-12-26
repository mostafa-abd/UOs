/** Settings > Backup: a copy of everything on a USB disk, and earlier versions on this computer. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, installed, onSystem, system } from '../core/system.js';
import {
  describeBackup,
  describeRoom,
  describeUnread,
  goodDisks,
  leftOut,
  nameOfBackup,
  often,
  problemWithPassword,
} from '../data/backup.js';
import { listDisks } from '../data/disks.js';
import { formatBytes } from '../data/home-files.js';
import { nameOf } from '../data/past.js';
import { symbol } from '../art/icons.js';
import { attempt } from '../shell/device.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { ask as askWith } from './archive-dialogs.js';
import { chooseFolder } from './file-dialog.js';
import { bringPart, initBringBack } from './bring-back.js';
import { openForm, refuse, secret, send } from './password-dialog.js';
import { copiesPart, initSettingsCopies, loadCopies } from './settings-copies.js';
import { initStartOver, loadStartOver, startOverPart } from './start-over.js';
import { button, group, heading, intro, menuRow, row, switchRow } from './settings-rows.js';

let backup = null;
/** Earlier versions on this computer: { on, possible, times }. */
let past = null;

const draw = () => renderWindow('settings');
const ask = (title, text, buttons) => askWith(title, text, buttons, '', 'settings');
const buttons = (...list) => `<span class="setting-buttons">${list.join('')}</span>`;

export async function loadBackup() {
  [backup, past] = await Promise.all([
    call('backup.state').catch(() => backup),
    call('past.state').catch(() => past),
    loadCopies(),
    loadStartOver(),
  ]);
  draw();
}

/* ---------- The backup ---------- */

const bar = ({ percent }) =>
  percent === null || percent === undefined
    ? '<div class="job-bar busy" role="progressbar" aria-label="Backup"><i></i></div>'
    : `<div class="job-bar" role="progressbar" aria-label="Backup" aria-valuenow="${percent}" aria-valuemin="0" aria-valuemax="100"><i style="width:${percent}%"></i></div>`;

function nowPart() {
  const { text, detail } = describeBackup(backup);
  const running = backup?.running;
  const act = running
    ? button('backup:stop', '', 'Stop')
    : backup?.on
      ? button('backup:now', '', 'Back Up Now', !backup.there && !backup.server)
      : '';
  return group(
    row(esc(text), act, `${esc(detail)}${running ? bar(running) : ''}`),
    ...(backup?.on && backup.unread
      ? [
          row(
            'Files that are not in the last backup',
            `<span class="value">${backup.unread.count}</span>`,
            esc(describeUnread(backup.unread)),
          ),
        ]
      : []),
    ...(backup?.on && backup.there && backup.whole
      ? [row(esc(backup.name), `<span class="value">${esc(describeRoom(backup))}</span>`)]
      : []),
  );
}

function disksPart() {
  const disks = goodDisks(listDisks());
  return (
    heading('Choose a disk') +
    group(
      ...(disks.length
        ? disks.map(({ id, name, size, server }) =>
            row(
              esc(name),
              button('backup:use', String(id), 'Use…', Boolean(backup?.running)),
              server ? 'On another computer' : formatBytes(size),
            ),
          )
        : [
            row(
              'No disk is connected',
              '',
              'A USB disk, a large USB stick or a shared folder in Files › Network is suitable',
            ),
          ]),
    ) +
    '<p class="setting-note">A disk with more space than your files need is best, so that it can keep earlier versions from many days.</p>'
  );
}

function choicesPart() {
  const folders = backup.leave ?? [];
  return (
    group(
      menuRow(
        'data-backup-every',
        'How often',
        often,
        backup.every,
        'While the disk is connected, when the computer is idle, and not with a low battery',
      ),
      row(
        backup.locked ? 'Protected with a password' : 'Without a password',
        button('backup:leave', '', 'Stop Using This Disk…'),
        backup.locked
          ? 'No one can read it without the password, including you'
          : 'Anyone who has the disk can read it',
      ),
    ) +
    heading('Left out') +
    group(
      ...folders.map((path) =>
        row(
          `<span dir="auto">${esc(nameOf(path))}</span>`,
          `<button class="round-button" ${on('backup:include', path)} title="Back up again" aria-label="Back up ${esc(nameOf(path))} again">${symbol('close', 2)}</button>`,
          esc(path),
        ),
      ),
      ...leftOut.map(([name, why]) => row(name, '', why)),
      row('Another folder', button('backup:exclude', '', 'Leave Out…')),
    )
  );
}

/* ---------- On this computer ---------- */

function pastPart() {
  if (!past) return '';
  const count = past.times?.length ?? 0;
  if (past.possible === false)
    return (
      heading('Earlier versions') +
      group(row('Not on this disk', '', 'The disk of this computer has another format'))
    );
  return (
    heading('Earlier versions') +
    group(
      switchRow(
        'Keep earlier versions of files',
        past.on,
        on('backup:past'),
        'Once an hour, on this computer. It takes only the space of what has changed',
      ),
      row(
        count ? `${count} version${count === 1 ? '' : 's'}` : 'No version yet',
        buttons(
          button('backup:keep', '', 'Keep a Version Now'),
          button('past:show', 'folder=', 'Go Back in Time…', !count),
        ),
        'All hours of the last day, and a month of days',
      ),
      row('Delete All', button('backup:forget', '', 'Delete…', !count)),
    ) +
    '<p class="setting-note">They help when a file was changed or deleted. Only a backup on another disk helps if the disk fails or the computer is lost.</p>'
  );
}

export function backupPane() {
  const head = intro('backup', 'Copies of your files, in case you need them.');
  if (!installed)
    return (
      head +
      group(
        row(
          'After installing',
          '',
          system
            ? 'A live system deletes everything when it is turned off. Once it is installed on a disk, it can make backups.'
            : 'An installed system makes backups.',
        ),
      )
    );
  return (
    head +
    nowPart() +
    (backup?.on ? choicesPart() : backup ? disksPart() : '') +
    (backup ? bringPart(backup) : '') +
    pastPart() +
    copiesPart() +
    startOverPart()
  );
}

/* ---------- Beginning ---------- */

const NOTE =
  'The first backup takes some time. You can continue working, and existing files on the disk stay. With a password, no one can read the backup without it. Keep the password in another place, because no one can help if it is lost.';

async function use(id) {
  const disk = goodDisks(listDisks()).find((one) => String(one.id) === id);
  if (!disk) return;
  let found;
  try {
    found = await call('backup.found', id);
  } catch ({ message }) {
    return notify('settings', 'This disk was not opened', message);
  }
  let folder = '';
  if (found.length) {
    folder = await ask(
      `“${disk.name}” already contains a backup`,
      'You can continue with it, or begin a new one beside it.',
      [
        ['', 'Cancel'],
        ['new', 'Begin a New Backup'],
        ...found
          .slice(0, 3)
          .reverse()
          .map((one) => [esc(one.folder), `Continue With ${esc(nameOfBackup(one))}`]),
      ],
    );
    if (!folder) return;
  }
  const old = found.find((one) => one.folder === folder);
  if (old && !old.locked) return begin(id, old.folder, '');
  openForm('backup-start', {
    title: old ? 'Password of the backup' : `Back up to “${esc(disk.name)}”?`,
    text: old ? 'It was chosen when this backup began.' : NOTE,
    fields: old
      ? secret('backup-password', 'Password')
      : (
          secret('backup-password', 'Password (optional)') +
          secret('backup-again', 'Repeat the password')
        ).replaceAll(' required', ''),
    go: old ? 'Go On' : 'Back Up',
    data: `data-disk="${esc(id)}" data-folder="${esc(old?.folder ?? '')}"`,
  });
}

async function begin(id, folder, password) {
  if (await attempt('The backup did not begin', 'backup.start', id, folder, password)) loadBackup();
}

async function submitStart(form) {
  const [password, again] = [...form.querySelectorAll('input')].map((input) => input.value);
  const { disk, folder } = form.dataset;
  const wrong = folder ? '' : problemWithPassword(password, again);
  if (wrong) return refuse(form, wrong);
  if (await send(form, 'Please wait…', () => call('backup.start', disk, folder, password)))
    loadBackup();
}

/* ---------- Choices ---------- */

async function change(title, name, ...args) {
  await attempt(title, name, ...args);
  loadBackup();
}

async function exclude() {
  const path = await chooseFolder('', 'Leave Out');
  if (!path) return;
  if (path.startsWith('/'))
    return notify('settings', 'Backup', 'Other disks are not included in the backup.');
  if (!backup.leave.includes(path))
    change('The setting was not changed', 'backup.set', 'leave', [...backup.leave, path]);
}

async function leave() {
  const sure = await ask(
    `Stop using “${backup.name}”?`,
    'No more backups are made. The backups on the disk stay there, and you can continue with them later.',
    [
      ['', 'Cancel'],
      ['yes', 'Stop Using Disk'],
    ],
  );
  if (sure) change('The setting was not changed', 'backup.leave');
}

const askForget = () =>
  openForm('past-forget', {
    title: 'Delete all earlier versions?',
    text: 'Your files stay as they are now, but you cannot go back to earlier versions. A backup on another disk is not changed. Enter your password.',
    fields: secret('past-password', 'Password'),
    go: 'Delete',
  });

async function submitForget(form) {
  const password = $('input', form).value;
  if (await send(form, 'Deleting…', () => call('past.forget', password))) loadBackup();
}

export function initBackupPane() {
  if (!installed) return;
  initBringBack(loadBackup);
  initSettingsCopies(draw);
  initStartOver(loadBackup);
  registerActions({
    'backup:use': use,
    'backup:now': () => change('The backup did not begin', 'backup.now'),
    'backup:stop': () => change('It was not stopped', 'backup.stop'),
    'backup:exclude': exclude,
    'backup:include': (path) =>
      change(
        'The setting was not changed',
        'backup.set',
        'leave',
        backup.leave.filter((one) => one !== path),
      ),
    'backup:leave': leave,
    'backup:past': () => change('The setting was not changed', 'past.set', !past.on),
    'backup:keep': () => change('No version was kept', 'past.keep'),
    'backup:forget': askForget,
  });
  onSystem('backup', (state) => {
    // A backup also keeps a version on this computer.
    const isOver = backup?.running && !state.running;
    backup = state;
    draw();
    if (isOver) loadBackup();
  });
  onSystem('disks', () => setTimeout(draw));
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'backup-start') submitStart(target);
    if (target.dataset.form === 'past-forget') submitForget(target);
  });
  document.addEventListener('change', ({ target }) => {
    if ('backupEvery' in target.dataset)
      change('The setting was not changed', 'backup.set', 'every', target.value);
  });
}

export const backupRow = () =>
  row(
    'Backup',
    button('settings:open', 'backup', 'Open…'),
    'Copies on another disk, earlier versions of files, and starting again',
  );
