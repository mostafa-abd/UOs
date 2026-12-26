/** Words for the backup. The bridge makes it, see system/src/backup/mod.rs. */
import { formatBytes } from './home-files.js';
import { dayOf, momentOf } from './past.js';

const steps = {
  prepare: 'Preparing…',
  room: 'Making space for the new version…',
  copy: 'Copying new items…',
  tidy: 'Cleaning up…',
  check: 'Checking the whole backup…',
  look: 'Reading the backup…',
  files: 'Restoring your files…',
  settings: 'Restoring settings and data…',
};

export const often = [
  ['hour', 'Every hour'],
  ['day', 'Every day'],
  ['never', 'Only when I ask'],
];

/** What is never in a backup: [name, why]. */
export const leftOut = [
  ['The Trash', ''],
  ['Caches', 'Apps keep them only for speed'],
  ['Apps from the Store', 'A list of them is kept, together with their data'],
  ['Android apps and their data', ''],
  ['The system itself', 'It can be restored by installing it again'],
];

/** { text, detail } for the first row. */
export function describeBackup(state, now = Date.now()) {
  if (!state) return { text: 'Searching…', detail: '' };
  if (state.running) {
    const text = steps[state.running.step] ?? 'Working…';
    return { text, detail: 'You can continue working' };
  }
  if (!state.on)
    return {
      text: 'There is no backup yet',
      detail: 'Connect a USB disk or a server and choose it here. Its existing files stay',
    };
  const last = state.last ? momentOf(state.last, now) : null;
  if (state.problem)
    return {
      text: 'The last backup failed',
      detail: `${state.problem}.${last ? ` The previous one is from ${last}` : ''}`,
    };
  const size = state.size ? ` · ${formatBytes(state.size)}` : '';
  const text = last ? `Last backup: ${last}` : 'The first backup starts soon';
  if (!state.there)
    return {
      text,
      detail: `“${state.name}” is not connected. The backup continues when ${state.server ? 'the server responds' : 'the disk is connected again'}`,
    };
  return { text, detail: `On “${state.name}”${size}` };
}

/** { count, first } of the files that could not be read. */
export const describeUnread = ({ first }) =>
  `They belong to another user, or they are damaged. The first one is “${first[0]}”`;

export const describeRoom = ({ free, whole }) =>
  `${formatBytes(free)} of ${formatBytes(whole)} free`;

/** Disks that can hold a backup, and servers that take files at once. */
export const goodDisks = (disks) =>
  disks.filter(
    ({ state, disc, readOnly, phone, server, inside }) =>
      state === 'ready' &&
      // What is inside the computer is lost together with it.
      !(disc || readOnly || phone || inside) &&
      (!server || ['smb', 'sftp'].includes(server)),
  );

/** "mona on laptop, Today" */
export const nameOfBackup = ({ user, computer, last }, now = Date.now()) =>
  `${user} on ${computer}${last ? `, ${dayOf(last, now)}` : ''}`;

export const LEAST_LETTERS = 8;

/** What is wrong with a new password, or nothing. None at all is fine. */
export const problemWithPassword = (password, again) =>
  password && [...password].length < LEAST_LETTERS
    ? `The password needs ${LEAST_LETTERS} characters or more.`
    : password !== again
      ? 'The two passwords are not the same.'
      : '';
