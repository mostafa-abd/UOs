/** The PIN in System Settings: a short number for the locked screen, next to the password. */
import { registerActions } from '../core/actions.js';
import { call } from '../core/system.js';
import { problemWithPin } from '../data/pin.js';
import { attempt } from '../shell/device.js';
import { knownAccount, loadAccount } from '../shell/account.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { openForm, refuse, secret, send } from './password-dialog.js';
import { button, row } from './settings-rows.js';

export function pinRow({ pin }) {
  const change = button('pin:set', '', pin ? 'Change…' : 'Set…');
  const both = `<span class="setting-buttons">${button('pin:remove', '', 'Remove')}${change}</span>`;
  return row(
    'PIN',
    pin ? both : change,
    pin
      ? 'Opens the locked screen too, after the password was typed once since the start. After five wrong ones only the password does'
      : 'A short number that opens the locked screen in place of the password',
  );
}

const renew = () => loadAccount().then(() => renderWindow('settings'));

const digits = (id, label) =>
  secret(id, label).replace('maxlength="128"', 'maxlength="12" inputmode="numeric"');

function askPin() {
  openForm('pin', {
    title: knownAccount()?.pin ? 'Change the PIN' : 'Set a PIN',
    text: 'Four digits or more, for the locked screen. Starting the computer and changing the system still need the password.',
    fields:
      secret('pin-password', 'Your password') +
      digits('pin-new', 'New PIN') +
      digits('pin-again', 'New PIN again'),
    go: 'Set PIN',
  });
}

async function submitPin(form) {
  const [password, pin, again] = [...form.querySelectorAll('input')].map((field) => field.value);
  const problem = problemWithPin(pin, again);
  if (problem) return refuse(form, problem);
  const done = await send(form, 'One moment…', () => call('account.pin', password, pin));
  if (done) notify('settings', 'PIN', 'The locked screen takes it from now on.');
  renew();
}

export function initPin() {
  registerActions({
    'pin:set': askPin,
    'pin:remove': async () => {
      await attempt('The PIN is still there', 'account.noPin');
      renew();
    },
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'pin') submitPin(target);
  });
}
