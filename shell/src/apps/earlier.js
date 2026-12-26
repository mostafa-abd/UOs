/**
 * Earlier versions of files, as far as passwords are concerned: what was kept before something got
 * a password can still be read without it. Nothing here deletes them unless the user asks for it.
 */
import { registerActions, runAction } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { notify } from '../shell/notifications.js';
import { openForm, secret, send } from './password-dialog.js';

/** For the dialog that gives a password. */
export const stillReadable = (what) =>
  ` Earlier versions of ${what} stay readable on this computer until you delete them.`;

/** Whether there are any, and whether this system can delete them. */
export const hasEarlier = async () =>
  Boolean(system) &&
  call('vault.earlier')
    .then((some) => some && call('past.state'))
    .then(Boolean, () => false);

/** The button of the message that comes after a lock. Before it, the next version has it all again. */
export const earlierButton = {
  actions: [['delete', 'Delete Earlier Versions…']],
  act: (used) => used === 'delete' && runAction('earlier:delete'),
};

const askDelete = () =>
  openForm('earlier-delete', {
    title: 'Delete all earlier versions?',
    text: 'This deletes the earlier versions of all files on this computer, not only of what you locked. The files stay as they are now, but you cannot go back to earlier versions. A backup on another disk is not changed. Enter your password.',
    fields: secret('earlier-password', 'Password'),
    go: 'Delete All',
  });

async function submit(form) {
  const password = $('input', form).value;
  if (await send(form, 'Deleting…', () => call('past.forget', password)))
    notify('settings', 'Earlier versions', 'They were deleted, for all files.');
}

export function initEarlier() {
  registerActions({ 'earlier:delete': askDelete });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'earlier-delete') submit(target);
  });
}
