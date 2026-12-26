/** The user of this computer: the password and the lock of the screen. */
import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { call, installed, system } from '../core/system.js';
import { problemWithPassword } from '../data/setup.js';
import { knownAccount, loadAccount } from '../shell/account.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { openForm, refuse, secret, send } from './password-dialog.js';
import { initPeople, loadPeople, othersPart, ownRows } from './people-pane.js';
import { initPin, pinRow } from './pin.js';
import { initRecoveryKey, keyRows } from './recovery-key.js';
import { button, group, intro, row, value } from './settings-rows.js';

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
            ? 'This live system has no password. Anyone at this computer can use it'
            : 'Not available in the demo',
        ),
      ) +
      group(installRow('You choose your name and a password while installing'))
    );
  const account = knownAccount();
  if (!account) return head + group(value('Searching…', ''));
  if (account.guest)
    return (
      head +
      group(
        value('User', 'Guest'),
        row(
          'Your files',
          button('people:ask-leave', '', 'Sign Out…'),
          'They are kept in memory and are deleted when you sign out. Keep what you need on a USB stick',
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
      pinRow(account),
      row(
        'Lock the screen',
        button('lock', '', 'Lock Now'),
        'Also with Ctrl, the Windows key and Q, and before the computer sleeps',
      ),
    ) +
    othersPart(account) +
    (account.first === false ? '' : group(...keyRows(account))) +
    (account.encrypted
      ? '<p class="setting-note">The disk is encrypted. Without the password or a recovery key, no one can restore your files.</p>'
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
      secret('new-password-again', 'Repeat the new password'),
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

export function openAccountPane(id) {
  if (!installed) return;
  if (id === 'users') loadAccount().then(draw).then(loadPeople);
}

export function initAccountPane() {
  if (!installed) return;
  initRecoveryKey();
  initPeople();
  initPin();
  registerActions({ 'account:password': askNewPassword });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'new-password') submitNewPassword(target);
  });
}
