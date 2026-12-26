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
  const both = `<span class="setting-buttons">${button('pin:remove', '', 'Remove')}${button('pin:set', 'forgot', 'Forgot PIN?')}${change}</span>`;
  return row(
    'PIN',
    pin ? both : change,
    pin
      ? 'Also opens the locked screen, after the password was typed once since the start. After five wrong attempts, only the password is accepted'
      : 'A short number that opens the locked screen in place of the password',
  );
}

const renew = () => loadAccount().then(() => renderWindow('settings'));

const digits = (id, label) =>
  secret(id, label).replace('maxlength="128"', 'maxlength="12" inputmode="numeric"');

/** Nobody has to know the old PIN: the password is always enough for a new one. */
function askPin(forgot) {
  openForm('pin', {
    title: forgot ? 'Choose a new PIN' : knownAccount()?.pin ? 'Change the PIN' : 'Set a PIN',
    text: forgot
      ? 'You do not need the old one. With your password, you can choose a new PIN with four digits or more.'
      : 'Four digits or more, for the locked screen. Starting the computer and changing the system still require the password.',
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
  const done = await send(form, 'Please wait…', () => call('account.pin', password, pin));
  if (done) notify('settings', 'PIN', 'The locked screen accepts it from now on.');
  renew();
}

export function initPin() {
  registerActions({
    'pin:set': (why) => askPin(why === 'forgot'),
    'pin:remove': async () => {
      await attempt('The PIN was not removed', 'account.noPin');
      renew();
    },
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'pin') submitPin(target);
  });
}
