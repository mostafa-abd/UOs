/** Says in words how far the next big version of Debian is. The keeper knows it, see base.rs. */
import { dateText } from '../core/region.js';
import { sizeOf } from './updates.js';

const day = (seconds) => dateText(new Date(seconds * 1000), { month: 'long', day: 'numeric' });

const steps = {
  check: 'Checking whether the new version is compatible with this computer…',
  load: 'Downloading the new version. You can continue working…',
};

const parts = (count) => `${count} ${count === 1 ? 'part' : 'parts'} of the system`;

/** Whether the pane has anything to say about it. Most of the time it has not. */
export const isBaseShown = (state) =>
  Boolean(
    state &&
    (state.offered || state.running || state.ready || state.waiting || state.failed || state.error),
  );

/** { text, detail, actions } for the row. The actions are "load", "start" and "cancel". */
export function describeBase(state) {
  const name = `Debian ${state.next}`;
  if (state.running)
    return {
      text: `Getting ${name}`,
      detail: steps[state.step] ?? 'Please wait…',
      actions: ['cancel'],
    };
  if (state.waiting)
    return {
      text: `${name} will be installed at the restart`,
      detail: 'Restart when you do not need the computer for about an hour.',
      actions: ['cancel', 'restart'],
    };
  if (state.error)
    return {
      text: `${name} is not ready`,
      detail: `${state.error}. Nothing was changed.`,
      actions: state.ready ? ['cancel', 'start'] : state.offered ? ['load'] : [],
    };
  if (state.ready)
    return {
      text: `${name} has been downloaded`,
      detail: `It is installed while the computer restarts. ${parts(state.ready.count)} will be new.`,
      actions: ['cancel', 'start'],
    };
  if (state.failed)
    return {
      text: `${name} did not work`,
      detail: `The previous version has been restored since ${day(state.failed.time)}. None of your data is lost. You can try again after a later update.`,
      actions: state.offered ? ['load'] : [],
    };
  return {
    text: `${name} is ready for you`,
    detail: `The base of the system receives a new major version. Your files, apps and settings stay. Debian ${state.now} also continues to work.`,
    actions: ['load'],
  };
}

/** What the person should know before the yes: a list of whole sentences. */
export function warningsOf({ ready }) {
  if (!ready) return [];
  const { gone = [], foreign = [], size = 0 } = ready;
  return [
    size ? `The new version takes ${sizeOf(size)} on the disk.` : '',
    gone.length ? `These programs do not exist there and will be removed: ${gone.join(', ')}.` : '',
    foreign.length
      ? `Programs from these other places stay as they are, and may need an update from there: ${foreign.join(', ')}.`
      : '',
  ].filter(Boolean);
}

/** Until when the version from before the upgrade is kept, or nothing. */
export const describeWayBack = ({ back }) =>
  back
    ? `You can return to ${back.from ? `Debian ${back.from}` : 'the version from before the upgrade'} until ${day(back.until)}. Files that you create until then stay.`
    : '';
