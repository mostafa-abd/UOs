/** The user of this computer: the password, the lock of the screen, and updates of the system. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, installed, system } from '../core/system.js';
import { problemWithPassword } from '../data/setup.js';
import { describeUpdates, nameOfVersion } from '../data/updates.js';
import { attempt } from '../shell/device.js';
import { knownAccount, loadAccount } from '../shell/account.js';
import { notify } from '../shell/notifications.js';
import { renderWindow, windows } from '../shell/windows.js';
import { openForm, refuse, secret, send } from './password-dialog.js';
import { initPeople, loadPeople, othersPart, ownRows } from './people-pane.js';
import { initRecoveryKey, keyRows } from './recovery-key.js';
import { button, group, heading, intro, row, value } from './settings-rows.js';

const draw = () => renderWindow('settings');

/* ---------- Users & Password ---------- */

const installRow = (detail) =>
  row(
    'Install Universal OS',
    `<button class="text-button" ${on('window:open', 'setup')}>Install…</button>`,
    detail,
  );

export function usersPane() {
  const head = intro('users', 'Who uses this computer, and the password that protects it.');
  if (!installed)
    return (
      head +
      group(
        value('User', system ? 'This computer' : 'Demo User'),
        row(
          'Password',
          '<span class="value">None</span>',
          system
            ? 'This live system has none. Anyone at this computer can use it'
            : 'A demo has none',
        ),
      ) +
      group(installRow('You choose your name and a password while installing'))
    );
  const account = knownAccount();
  if (!account) return head + group(value('Looking…', ''));
  if (account.guest)
    return (
      head +
      group(
        value('User', 'Guest'),
        row(
          'Your files',
          button('people:ask-leave', '', 'Log Out…'),
          'They lie in memory and are gone when you log out. Keep what you need on a USB stick',
        ),
      )
    );
  return (
    head +
    ownRows(account) +
    group(
      row(
        'Password',
        button('account:password', '', 'Change…'),
        account.encrypted && account.first !== false
          ? 'Opens the disk at the start, and the locked screen'
          : 'Opens the locked screen',
      ),
      row(
        'Lock the screen',
        button('lock', '', 'Lock Now'),
        'Also with Ctrl, the Windows key and Q, and before the computer sleeps',
      ),
    ) +
    othersPart(account) +
    (account.first === false ? '' : group(...keyRows(account))) +
    (account.encrypted
      ? '<p class="setting-note">The disk is encrypted. Without the password or a recovery key, nobody can bring back your files.</p>'
      : '')
  );
}

function askNewPassword() {
  const { encrypted, first } = knownAccount() ?? {};
  const detail =
    encrypted && first !== false
      ? 'The new one also opens the disk when the computer starts.'
      : 'It opens the locked screen.';
  openForm('new-password', {
    title: 'Change the password',
    text: detail,
    fields:
      secret('old-password', 'Old password') +
      secret('new-password', 'New password') +
      secret('new-password-again', 'New password again'),
    go: 'Change',
  });
}

async function submitNewPassword(form) {
  const [old, next, again] = [...form.querySelectorAll('input')].map((field) => field.value);
  const problem = problemWithPassword(next, again);
  if (problem) return refuse(form, problem);
  const done = await send(form, 'Changing…', () => call('account.password', old, next));
  if (done) notify('settings', 'Password', 'The new password is used from now on.');
}

/* ---------- Updates ---------- */

let updates = null;
let timer;

async function loadUpdates() {
  clearTimeout(timer);
  updates = await call('updates.state').catch(() => updates);
  if (!windows.has('settings')) return;
  draw();
  if (updates?.running) timer = setTimeout(loadUpdates, 2500);
}

export function updatesPart() {
  if (!installed)
    return group(
      row(
        'Updates of the system',
        '<span class="value">After installing</span>',
        system
          ? 'A live system stays as it is. Once it is installed on a disk, it updates itself'
          : 'An installed system updates itself',
      ),
    );
  const { text, detail } = describeUpdates(updates);
  const { running, restart, old, versions = [] } = updates ?? {};
  const action =
    restart && !running
      ? `<button class="text-button" ${on('power:ask-restart')}>Restart…</button>`
      : button('updates:start', '', 'Update Now', running || old || !updates);
  const source =
    updates?.ours === false
      ? 'They come from Debian by themselves. The desktop itself still needs a new image.'
      : 'They come by themselves.';
  return (
    group(
      row(
        'Updates of the system',
        `<span class="setting-buttons"><span class="value">${text}</span>${action}</span>`,
        [esc(detail), ...(old || updates?.waits ? [] : [source])].join('<br>'),
      ),
    ) +
    (versions.length
      ? heading('Older versions') +
        group(
          ...versions.map((name) =>
            row(esc(nameOfVersion(name)), button('updates:back', name, 'Go Back…', running)),
          ),
        ) +
        '<p class="setting-note">If the computer does not start after an update, press Esc right after it was turned on and choose an older version there.</p>'
      : '')
  );
}

function askBack(version) {
  openForm('go-back', {
    title: 'Go back?',
    text: `The system becomes the one from ${esc(nameOfVersion(version).replace('Before', 'before'))}. Your files and apps stay, and you can return from there. Updates pause for a week. Enter your password.`,
    fields: secret('back-password', 'Password'),
    go: 'Go Back',
    data: `data-version="${esc(version)}"`,
  });
}

async function submitBack(form) {
  const { version } = form.dataset;
  const password = $('input', form).value;
  const done = await send(form, 'One moment…', () => call('updates.back', version, password));
  if (done) notify('settings', 'Older version', 'It is used after a restart.');
  loadUpdates();
}

/* ---------- Both ---------- */

export function openAccountPane(id) {
  if (!installed) return;
  if (id === 'users') loadAccount().then(draw).then(loadPeople);
  if (id === 'general') loadUpdates();
}

export function initAccountPane() {
  if (!installed) return;
  initRecoveryKey();
  initPeople();
  registerActions({
    'account:password': askNewPassword,
    'updates:start': async () => {
      if (await attempt('The update did not start', 'updates.start')) setTimeout(loadUpdates, 800);
    },
    'updates:back': askBack,
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'new-password') submitNewPassword(target);
    if (target.dataset.form === 'go-back') submitBack(target);
  });
}
