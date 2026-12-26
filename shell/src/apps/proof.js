/** Asks who is there before a saved password is shown. The password or the PIN of the account counts. */
import { $ } from '../core/dom.js';
import { call } from '../core/system.js';
import { afterForm, openForm, secret, send } from './password-dialog.js';

let waiting = null;

/**
 * Does the work, and once more after the password when the system wants it first. Nothing when the
 * person did not want to type it. Later on it asks again only after some minutes.
 */
export async function withProof(work) {
  try {
    return await work();
  } catch (error) {
    if (error.message !== 'password') throw error;
  }
  const isProven = await new Promise((resolve) => {
    waiting = resolve;
    openForm('proof', {
      title: 'Confirm your identity',
      text: 'Type the password of your account, or its PIN.',
      fields: secret('proof-password', 'Password or PIN'),
      go: 'Continue',
    });
    afterForm('proof', () => resolve(false));
  });
  return isProven ? work() : null;
}

export function initProof() {
  document.addEventListener('submit', async ({ target }) => {
    if (target.dataset.form !== 'proof') return;
    const password = $('#proof-password').value;
    await send(target, 'Please wait…', async () => {
      await call('passwords.prove', password);
      // Before the dialog is gone, which means "no" otherwise.
      waiting?.(true);
    });
  });
}
