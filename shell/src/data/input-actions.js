/**
 * What a button of the mouse or a single key can do. The bridge does the ones in `presses` and
 * the sound by itself, the rest is a shortcut of the shell, see data/shortcuts.js.
 */
export const actionGroups = [
  {
    name: 'Edit',
    list: [
      ['copy', 'Copy'],
      ['paste', 'Paste'],
      ['cut', 'Cut'],
      ['undo', 'Undo'],
      ['redo', 'Redo'],
      ['select-all', 'Select all'],
    ],
  },
  {
    name: 'Go',
    list: [
      ['back', 'Back'],
      ['forward', 'Forward'],
      ['close', 'Close the window'],
      ['minimize', 'Minimize the window'],
      ['next-app', 'Next app'],
    ],
  },
  {
    name: 'Desktop',
    list: [
      ['mission-control', 'Mission Control'],
      ['show-desktop', 'Show the desktop'],
      ['space-left', 'Desktop to the left'],
      ['space-right', 'Desktop to the right'],
      ['launcher', 'Apps'],
      ['search', 'Search'],
      ['notifications', 'Notification Center'],
      ['lock', 'Lock the screen'],
      ['input-next', 'Next input source'],
    ],
  },
  {
    name: 'Screen and Sound',
    list: [
      ['picture', 'Screenshot'],
      ['picture-area', 'Screenshot of a part'],
      ['play', 'Play or pause'],
      ['next-track', 'Next track'],
      ['last-track', 'Previous track'],
      ['louder', 'Louder'],
      ['quieter', 'Quieter'],
      ['mute', 'Mute'],
    ],
  },
];
const names = new Map(actionGroups.flatMap(({ list }) => list));
export const actionName = (id) => names.get(id);

/** The extra buttons of a mouse, as the compositor names them. Left and right stay as they are. */
export const mouseButtons = {
  middle: 'Middle button',
  side: 'Side button, back',
  extra: 'Side button, forward',
  back: 'Back button',
  forward: 'Forward button',
  task: 'Task button',
  'tilt-left': 'Wheel, left',
  'tilt-right': 'Wheel, right',
};
