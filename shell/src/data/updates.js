/** Says in words what the keeper knows about updates of an installed system. */
import { dateText, timeText } from '../core/region.js';

const running = {
  check: 'Looking for updates…',
  download: 'Downloading the update…',
  install: 'Installing the update. Leave the computer on…',
};

const day = (seconds) => {
  const date = new Date(seconds * 1000);
  return `${dateText(date, { month: 'short', day: 'numeric' })}, ${timeText(date)}`;
};

/** { text, detail } for the row "Updates of the system". */
export function describeUpdates(state) {
  if (!state) return { text: 'Looking…', detail: '' };
  if (state.running) return { text: 'Working', detail: running[state.step] ?? 'One moment…' };
  const checked = state.checked ? `Last looked ${day(state.checked)}.` : 'Not looked yet.';
  // Only one of the two servers worked, ours or the one of Debian.
  const missed = state.missed ? ` ${state.missed}.` : '';
  if (state.restart)
    return {
      text: 'Restart to finish',
      detail: `The new version is used after a restart.${missed}`,
    };
  if (state.old)
    return {
      text: 'Older version',
      detail:
        'An older version was chosen at the start. Updates wait until you restart, or go back to it for good.',
    };
  if (state.waits)
    return {
      text: 'Paused',
      detail: `You went back to an older version, so updates wait until ${day(state.waits)}. Update Now ends this.`,
    };
  if (state.error) return { text: 'Not finished', detail: `${state.error}. ${checked}` };
  if (!state.checked)
    return { text: 'Not looked yet', detail: 'The first look comes soon after the start.' };
  if (missed) return { text: 'Partly up to date', detail: `${missed.trim()} ${checked}` };
  return { text: 'Up to date', detail: checked };
}

/** "0.2.0" is a released version. A build in between has more: "0.2.0+git202612231010.5c0d2f5". */
export function nameOfSystem(version) {
  const [number, build] = (version || '').split('+');
  if (!number) return 'Version not known';
  const early = number.startsWith('0.') ? ', an early test version' : '';
  return `Version ${number}${build ? ` (${build})` : ''}${early}`;
}

/** "2026-12-23_09-10-05" is the name of a version, and the time when it was put aside. */
export function nameOfVersion(name) {
  const parts = name
    .match(/^(\d{4})-(\d\d)-(\d\d)_(\d\d)-(\d\d)/)
    ?.slice(1)
    .map(Number);
  if (!parts) return name;
  const [year, month, date, hour, minute] = parts;
  const time = new Date(year, month - 1, date, hour, minute);
  const day = dateText(time, { year: 'numeric', month: 'short', day: 'numeric' });
  return `Before the update of ${day}, ${timeText(time)}`;
}
