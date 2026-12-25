/** The user of this computer: the password and the lock of the screen. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { call, installed, system } from '../core/system.js';
import { problemWithPassword } from '../data/setup.js';
import { knownAccount, loadAccount } from '../shell/account.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { openForm, refuse, secret, send } from './password-dialog.js';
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
            ? 'This live system has none. Anyone at this computer can use it'
            : 'A demo has none',
        ),
      ) +
      group(installRow('You choose your name and a password while installing'))
    );
  const account = knownAccount();
  if (!account) return head + group(value('Looking…', ''));
  return (
    head +
    group(value('Name', esc(account.name)), value('Account', esc(account.user))) +
    group(
      row(
        'Password',
        button('account:password', '', 'Change…'),
        account.encrypted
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
    group(...keyRows(account)) +
    (account.encrypted
      ? '<p class="setting-note">The disk is encrypted. Without the password or a recovery key, nobody can bring back your files.</p>'
      : '')
  );
}

function askNewPassword() {
  const detail = knownAccount()?.encrypted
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

export function openAccountPane(id) {
  if (!installed) return;
  if (id === 'users') loadAccount().then(draw);
}

export function initAccountPane() {
  if (!installed) return;
  initRecoveryKey();
  initPin();
  registerActions({ 'account:password': askNewPassword });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'new-password') submitNewPassword(target);
  });
}
