/** Says in words what the keeper knows about updates of an installed system. */

const running = {
  check: 'Looking for updates…',
  download: 'Downloading the update…',
  install: 'Installing the update. Leave the computer on…',
};

const day = (seconds) =>
  new Date(seconds * 1000).toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });

/** { text, detail } for the row "Updates of the system". */
export function describeUpdates(state) {
  if (!state) return { text: 'Looking…', detail: '' };
  if (state.running) return { text: 'Working', detail: running[state.step] ?? 'One moment…' };
  const checked = state.checked ? `Last looked ${day(state.checked)}.` : 'Not looked yet.';
  if (state.restart)
    return { text: 'Restart to finish', detail: 'The new version is used after a restart.' };
  if (state.old)
    return {
      text: 'Older version',
      detail:
        'An older version was chosen at the start. Updates wait until you restart, or go back to it for good.',
    };
  if (state.error) return { text: 'Not finished', detail: `${state.error}. ${checked}` };
  if (!state.checked)
    return { text: 'Not looked yet', detail: 'The first look comes soon after the start.' };
  return { text: 'Up to date', detail: checked };
}

/** "2026-12-23_09-10-05" is the name of a version, and the time when it was put aside. */
export function nameOfVersion(name) {
  const parts = name
    .match(/^(\d{4})-(\d\d)-(\d\d)_(\d\d)-(\d\d)/)
    ?.slice(1)
    .map(Number);
  if (!parts) return name;
  const [year, month, date, hour, minute] = parts;
  return `Before the update of ${new Date(year, month - 1, date, hour, minute).toLocaleString(
    'en-US',
    { year: 'numeric', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' },
  )}`;
}
