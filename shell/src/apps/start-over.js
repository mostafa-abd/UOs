/** Settings > Backup: "Reset this computer". The keeper does it at the next start, before the desktop. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { saveNow } from '../core/prefs.js';
import { dateText } from '../core/region.js';
import { call } from '../core/system.js';
import { knownAccount } from '../shell/account.js';
import { attempt } from '../shell/device.js';
import { ask } from './archive-dialogs.js';
import { openForm, secret, send } from './password-dialog.js';
import { button, group, heading, row } from './settings-rows.js';

/**
 * { waits: what comes at the next start, undo: until when a reset can be taken back, in seconds,
 *   failed: why the last one stopped }
 */
let state = {};
const dayName = (seconds) => dateText(new Date(seconds * 1000), { month: 'long', day: 'numeric' });
let refresh = () => {};
/** Whether the user manages this computer. */
const canChange = () => knownAccount()?.admin !== false;

/** What each of them does, before the password. */
const kinds = {
  settings: {
    title: 'Reset, and keep the files?',
    text: 'After a restart the desktop is as new. Your files, notes, reminders, events, contacts and saved servers stay. Settings, other accounts, passwords in the browser, apps and what they have saved are put aside, and for 30 days you can bring them back. Enter your password.',
    go: 'Reset',
  },
  everything: {
    title: 'Remove everything?',
    text: 'After a restart, the files, earlier versions, settings, apps and accounts of everybody on this computer are gone, and so are its networks, paired devices and printers. Nobody can bring them back without a backup. The system, the names and the passwords stay. Enter your password.',
    go: 'Remove Everything',
  },
  undo: {
    title: 'Bring back the settings and apps?',
    text: 'After a restart, settings, accounts and apps are as they were before the reset. What was set up or installed since then goes away. Files, notes, reminders, events, contacts and saved servers stay as they are now. Enter your password.',
    go: 'Bring Back',
  },
  forget: {
    title: 'Delete the settings and apps from before?',
    text: 'This frees their room on the disk, and the reset cannot be taken back any more. What you use now stays. Enter your password.',
    go: 'Delete',
  },
};

export async function loadStartOver() {
  state = await call('reset.state').catch(() => ({}));
}

export function startOverPart() {
  const { waits, undo, failed } = state ?? {};
  if (waits)
    return (
      heading('Start again') +
      group(
        row(
          waits === 'undo'
            ? 'Settings and apps come back at the next start'
            : 'This computer is reset at the next start',
          `<span class="setting-buttons">${button('start-over:stop', '', waits === 'undo' ? 'Cancel' : 'Do Not Reset')}${button('power:ask-restart', '', 'Restart…')}</span>`,
          'Only if that is within an hour',
        ),
      )
    );
  return (
    heading('Start again') +
    group(
      ...(failed ? [row('The last reset was not finished', '', esc(failed))] : []),
      row(
        canChange() ? 'Reset this computer' : 'Reset my account',
        button('start-over:ask', '', 'Reset…'),
        canChange()
          ? 'With your files or without them. For a problem that nothing else solves, or before you give the computer away'
          : 'Only what belongs to you, and your files stay. For a problem that nothing else solves',
      ),
      ...(undo
        ? [
            row(
              'Settings and apps from before the reset',
              `<span class="setting-buttons">${button('start-over:choose', 'forget', 'Delete…')}${button('start-over:choose', 'undo', 'Bring Back…')}</span>`,
              `They are kept until ${esc(dayName(undo))}`,
            ),
          ]
        : []),
    )
  );
}

async function askWhat() {
  const what = await ask(
    canChange() ? 'Reset this computer?' : 'Reset your account?',
    canChange()
      ? 'The system starts as if it was new. If you want to go on using it, keep your files. If somebody else gets it, remove everything.'
      : 'Your account starts as if it was new, and your files stay. Other people on this computer notice nothing.',
    [
      ['', 'Cancel'],
      ...(canChange() ? [['everything', 'Remove Everything…']] : []),
      ['settings', 'Keep My Files…'],
    ],
    '',
    'settings',
  );
  if (what) choose(what);
}

function choose(what) {
  const { title, text, go } = kinds[what];
  const older =
    what === 'settings' && state?.undo
      ? 'What the reset before has put aside is deleted then. '
      : '';
  openForm('start-over', {
    title,
    text: text.replace('Enter your', `${older}Enter your`),
    fields: secret('start-over-password', 'Password'),
    go,
    data: `data-what="${what}"`,
  });
}

async function submit(form) {
  const password = $('input', form).value;
  const { what } = form.dataset;
  await saveNow();
  if (await send(form, 'Please wait…', () => call('reset.ask', what, password))) {
    refresh();
    if (what !== 'forget') runAction('power:ask-restart');
  }
}

async function stop() {
  await attempt('The reset was not cancelled', 'reset.ask', '', '');
  refresh();
}

/** `load` loads the pane again. */
export function initStartOver(load) {
  refresh = load;
  registerActions({
    'start-over:ask': askWhat,
    'start-over:choose': choose,
    'start-over:stop': stop,
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'start-over') submit(target);
  });
}
