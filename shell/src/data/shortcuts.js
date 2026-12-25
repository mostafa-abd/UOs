/**
 * Every shortcut that can be changed. Settings lists them, menus show their keys, and those with
 * `above` go to the compositor, which passes them on whatever app has the focus.
 *
 * keys    standard keys. On a PC, ⌘ is the Windows key, ⌥ is Alt and ⌃ is Ctrl. In the apps of the
 *         shell, Alt alone also counts as ⌘
 * inside  more standard keys, which only work while the shell is in front, because apps need them
 * above   works in every app. The bridge passes on the id, see `keys` in shell/real-windows.js
 * run     the action and its value. The row of a menu with the same action shows the keys.
 *         Without a value it is any row with this action and these standard keys
 * rows    the same for keys that only the compositor and the rows of menus know
 * held    may also be keys such as ⌥⇧, without a letter
 * windows more standard keys in the Windows style, where the Windows key is no key of the apps
 * mac     the same for the Mac style
 *
 * In a `local` group, the first word of an id is the app that the shortcut belongs to.
 */
const above = (id, name, keys, run, inside = []) => ({ id, name, keys, run, inside, above: true });
const menu = (id, name, keys, ...run) => ({ id, name, keys: [keys], run, inside: [] });
/** What people who come from Windows or from a Mac press for it, on top of the other keys. */
const usual = (windows, mac, one) => ({ ...one, windows, mac });

export const shortcutGroups = [
  {
    name: 'System',
    list: [
      usual(['⌘S'], [], above('search', 'Search', ['⌘Space'], ['search'], ['⌃Space'])),
      usual(['⌘'], [], above('launcher', 'Apps', ['⌃⌥A'], ['launcher'], ['F4'])),
      usual(
        ['⌘N'],
        [],
        above('notifications', 'Notification Center', ['⌃⌥N'], ['notification-center']),
      ),
      usual(['⌘A'], [], above('control-center', 'Control Center', [], ['control-center'])),
      usual(['⌘E'], [], above('open-files', 'Files', [], ['window:open', 'files'])),
      usual(['⌘I'], [], above('open-settings', 'System Settings', [], ['window:open', 'settings'])),
      usual(['⌘R'], [], above('run', 'Run a program', [], ['run:open'])),
      usual(['⌘X'], [], above('quick-menu', 'Menu of the system', [], ['quick-menu'])),
      menu('settings', 'Settings', '⌘,', 'window:open', 'settings'),
      above('dock-hide', 'Hide or show the Dock', ['⌥⌘D'], ['dock:toggle-hide']),
      usual(['⌘L'], [], above('lock', 'Lock the screen', ['⌃⌘Q'], ['lock'])),
      above('force-quit', 'Force quit', ['⌥⌘⎋'], ['force-quit']),
      above('open-activity', 'Activity', ['⌃⇧⎋'], ['window:open', 'activity']),
      above('leave', 'Lock, sleep or shut down', ['⌃⌥⌦'], ['leave:open']),
      usual(['⌃⌘V'], [], above('open-sound', 'Sound', [], ['settings:open', 'sound'])),
      usual(['⌘P'], [], above('open-displays', 'Displays', [], ['settings:open', 'displays'])),
      usual(
        ['⌘U'],
        [],
        above('open-accessibility', 'Accessibility', [], ['settings:open', 'accessibility']),
      ),
    ],
  },
  {
    name: 'Apps in the Dock',
    list: Array.from({ length: 9 }, (_, at) =>
      usual(
        [`⌘${at + 1}`],
        [],
        above(`dock-${at + 1}`, `App ${at + 1} in the Dock`, [], ['dock:number', `${at + 1}`]),
      ),
    ),
  },
  {
    name: 'Input Sources',
    list: [{ ...above('input-next', 'Next input source', ['⌥⇧'], ['input:next']), held: true }],
  },
  {
    name: 'Windows',
    list: [
      usual([], ['⌘⇥'], above('next-app', 'Next open app', ['⌥⇥'])),
      above('last-app', 'Previous open app', ['⇧⌘⇥', '⌥⇧⇥']),
      { ...above('close', 'Quit the app', ['⌘Q', '⌥F4']), rows: ['window:close'] },
      {
        ...usual([], ['⌘M'], above('minimize', 'Minimize the window', ['⌘H'])),
        rows: ['window:minimize', 'window:hide'],
      },
      usual(
        ['⌘M'],
        [],
        above('minimize-all', 'Minimize all windows', ['⌥⌘M'], ['windows:minimize-all']),
      ),
      usual(['⇧⌘M'], [], above('restore-all', 'Bring them back', [], ['windows:restore-all'])),
      usual([], ['⌘`'], above('next-own', 'Next window of the app', ['⌥`'], ['windows:next-own'])),
      menu('hide-others', 'Hide the other apps', '⌥⌘H', 'window:hide-others'),
      menu('close-tab', 'Close the tab', '⌘W', 'tabs:close-front'),
      menu('close-window', 'Close the window, with tabs', '⇧⌘W', 'window:close'),
      menu('close-only', 'Close the window, without tabs', '⌘W', 'window:close'),
      { ...above('full-screen', 'Full screen', ['⌃⌘F']), rows: ['window:zoom'] },
      above('window-menu', 'Menu of the window', ['⌥Space'], ['snap:menu']),
    ],
  },
  {
    name: 'Writing',
    list: [
      usual(
        ['⌘.', '⌘;'],
        [],
        above('insert-emoji', 'Emoji and symbols', ['⌃⌘Space'], ['insert:emoji']),
      ),
      usual(['⌘V'], ['⌃⌘V'], above('insert-copies', 'What was copied', [], ['insert:copies'])),
      above('paste-plain', 'Paste as plain text', ['⌃⌥⌘V'], ['paste:plain']),
    ],
  },
  {
    name: 'Windows Side by Side',
    list: [
      usual(['⌘←'], ['⌃⌘←'], above('snap-left', 'To the left', [], ['snap:step', 'left'])),
      usual(['⌘→'], ['⌃⌘→'], above('snap-right', 'To the right', [], ['snap:step', 'right'])),
      usual(['⌘↑'], ['⌃⌘↑'], above('snap-up', 'Fill, or up', [], ['snap:step', 'up'])),
      usual(['⌘↓'], ['⌃⌘↓'], above('snap-down', 'Smaller, or down', [], ['snap:step', 'down'])),
      usual(['⌥⌘↑'], [], above('snap-upper', 'To the top half', [], ['snap:act', 'top'])),
      usual(['⌥⌘↓'], [], above('snap-lower', 'To the bottom half', [], ['snap:act', 'bottom'])),
      above('snap-center', 'In the middle', ['⌃⌘C'], ['snap:act', 'center']),
      usual(['⌘Z'], [], above('snap-layouts', 'Layouts', [], ['snap:menu'])),
      above('snap-top', 'Always on top', ['⌃⌘T'], ['snap:act', 'on-top']),
      usual(
        ['⇧⌘←'],
        [],
        above('snap-display-left', 'To the display on the left', [], ['snap:act', 'display-left']),
      ),
      usual(
        ['⇧⌘→'],
        [],
        above(
          'snap-display-right',
          'To the display on the right',
          [],
          ['snap:act', 'display-right'],
        ),
      ),
      above('snap-desk-left', 'To the desktop on the left', [], ['snap:desk', '-1']),
      above('snap-desk-right', 'To the desktop on the right', [], ['snap:desk', '1']),
    ],
  },
  {
    name: 'Mission Control and Desktops',
    list: [
      usual(
        ['⌘⇥'],
        [],
        above('mission-control', 'Mission Control', ['⌃⌥↑'], ['mission-control'], ['⌃↑', 'F3']),
      ),
      above('app-windows', 'Windows of the app', ['⌃⌥↓'], ['mission-control:app'], ['⌃↓']),
      usual(
        ['⌘D'],
        [],
        above('show-desktop', 'Show the desktop', ['⌃⌥D'], ['desktop:show'], ['F11']),
      ),
      usual(
        ['⌃⌘←'],
        [],
        above('space-left', 'Desktop to the left', ['⌃⌥←'], ['space:step', '-1'], ['⌃←']),
      ),
      usual(
        ['⌃⌘→'],
        [],
        above('space-right', 'Desktop to the right', ['⌃⌥→'], ['space:step', '1'], ['⌃→']),
      ),
      usual(['⌃⌘D'], [], above('space-new', 'New desktop', [], ['desks:new'])),
      usual(['⌃⌘F4'], [], above('space-close', 'Close the desktop', [], ['desks:close'])),
    ],
  },
  {
    name: 'Screenshots',
    list: [
      above('picture', 'Picture of the whole screen', ['⇧⌘3', 'Print'], ['capture:picture']),
      usual(
        ['⇧⌘S'],
        [],
        above('picture-area', 'Picture of a part of the screen', ['⇧⌘4'], ['capture:area']),
      ),
      above('picture-tools', 'Screenshot and recording options', ['⇧⌘5'], ['capture:tools']),
      above('picture-window', 'Picture of the window in front', ['⌥Print'], ['capture:window']),
      usual(
        ['⌥⌘R'],
        [],
        above('record', 'Start or stop recording the screen', [], ['capture:record']),
      ),
      usual(
        ['⇧⌘T'],
        [],
        above('screen-text', 'Copy text or a QR code from the screen', [], ['capture:text']),
      ),
      usual(
        ['⇧⌘C'],
        [],
        above('screen-color', 'Copy a color from the screen', [], ['capture:color']),
      ),
      above('screen-ruler', 'Measure on the screen', [], ['capture:ruler']),
    ],
  },
  {
    name: 'Sound and Display',
    list: [
      above('louder', 'Louder', ['VolumeUp']),
      above('quieter', 'Quieter', ['VolumeDown']),
      above('mute', 'Mute', ['Mute']),
      above('play', 'Play or pause', ['Play']),
      above('next-track', 'Next track', ['NextTrack']),
      above('last-track', 'Previous track', ['LastTrack']),
      above('brighter', 'Brighter', ['BrightnessUp']),
      above('darker', 'Darker', ['BrightnessDown']),
    ],
  },
  {
    name: 'Tabs',
    list: [
      menu('new-tab', 'New tab', '⌘T', 'tabs:new'),
      { ...menu('next-tab', 'Next tab', '⌃⇥', 'tabs:step', '1'), inside: ['⇧⌘]'] },
      { ...menu('last-tab', 'Previous tab', '⌃⇧⇥', 'tabs:step', '-1'), inside: ['⇧⌘['] },
      menu('all-tabs', 'Show all tabs', '⇧⌘\\', 'tabs:overview'),
      menu('tab-bar', 'Show or hide the tab bar', '⇧⌘T', 'tabs:bar'),
    ],
  },
  {
    name: 'Edit',
    list: [
      menu('undo', 'Undo', '⌘Z', 'edit', 'undo'),
      menu('redo', 'Redo', '⇧⌘Z', 'edit', 'redo'),
      { ...menu('cut', 'Cut', '⌘X', 'edit', 'cut'), also: 'files:cut' },
      { ...menu('copy', 'Copy', '⌘C', 'edit', 'copy'), also: 'files:copy' },
      { ...menu('paste', 'Paste', '⌘V', 'edit', 'paste'), also: 'files:paste' },
      menu('select-all', 'Select all', '⌘A', 'edit', 'selectAll'),
    ],
  },
  {
    name: 'Files',
    local: true,
    list: [
      menu('files-window', 'New window', '⌘N', 'files:window'),
      menu('files-new', 'New folder', '⇧⌘N', 'files:new'),
      menu('files-open', 'Open', '⌘↓', 'files:open'),
      menu('files-up', 'Enclosing folder', '⌘↑', 'files:up'),
      menu('files-back', 'Back', '⌘[', 'files:back'),
      menu('files-forward', 'Forward', '⌘]', 'files:forward'),
      menu('files-info', 'Get info', '⌘I', 'info:show'),
      menu('files-look', 'Quick Look', '⌘Y', 'files:look'),
      menu('files-duplicate', 'Duplicate', '⌘D', 'files:duplicate'),
      menu('files-trash', 'Move to Trash', '⌘⌫', 'files:trash'),
      menu('files-empty', 'Empty the Trash', '⇧⌘⌫', 'files:empty-ask'),
      menu('files-find', 'Find', '⌘F', 'search'),
      menu('files-documents', 'Documents', '⇧⌘O', 'files:go', 'documents'),
      menu('files-desktop', 'Desktop', '⇧⌘D', 'files:go', 'desktop'),
      menu('files-downloads', 'Downloads', '⌥⌘L', 'files:go', 'downloads'),
      menu('files-home', 'Home', '⇧⌘H', 'files:go', 'home'),
      menu('files-applications', 'Applications', '⇧⌘A', 'files:go', 'applications'),
    ],
  },
  {
    name: 'Browser',
    local: true,
    list: [
      menu('browser-address', 'Open a location', '⌘L', 'browser:address'),
      menu('browser-tabs', 'Vertical tabs', '⇧⌘L', 'browser:tabs'),
      menu('browser-reload', 'Reload the page', '⌘R', 'browser:reload'),
      menu('browser-back', 'Back', '⌘[', 'browser:back'),
      menu('browser-forward', 'Forward', '⌘]', 'browser:forward'),
      menu('browser-home', 'Home', '⇧⌘H', 'browser:go', 'start'),
    ],
  },
  {
    name: 'Text Editor',
    local: true,
    list: [
      menu('editor-new', 'New', '⌘N', 'editor:new'),
      menu('editor-open', 'Open', '⌘O', 'editor:open-ask'),
      menu('editor-save', 'Save', '⌘S', 'editor:save'),
      menu('editor-save-as', 'Save as', '⇧⌘S', 'editor:save-as'),
      menu('editor-find', 'Find', '⌘F', 'editor:find'),
      menu('editor-replace', 'Find and replace', '⌥⌘F', 'editor:find-replace'),
      menu('editor-next', 'Next match', '⌘G', 'editor:next', '1'),
      menu('editor-last', 'Previous match', '⇧⌘G', 'editor:next', '-1'),
      menu('editor-bigger', 'Bigger text', '⌘+', 'editor:size', '1'),
      menu('editor-smaller', 'Smaller text', '⌘-', 'editor:size', '-1'),
      menu('editor-normal', 'Actual size', '⌘0', 'editor:size', ''),
    ],
  },
  {
    name: 'Mail',
    local: true,
    list: [
      menu('mail-compose', 'New message', '⌘N', 'mail:compose'),
      menu('mail-refresh', 'Get new mail', '⇧⌘N', 'mail:refresh'),
      menu('mail-send', 'Send', '⇧⌘D', 'mail:send'),
      menu('mail-draft', 'Save as draft', '⌘S', 'mail:save-draft'),
      menu('mail-attach', 'Attach a file', '⇧⌘A', 'mail:attach'),
      menu('mail-reply', 'Reply', '⌘R', 'mail:reply'),
      menu('mail-reply-all', 'Reply to all', '⇧⌘R', 'mail:reply-all'),
      menu('mail-forward', 'Forward', '⇧⌘F', 'mail:forward'),
      menu('mail-flag', 'Flag', '⇧⌘L', 'mail:flag'),
      menu('mail-unread', 'Mark as read or unread', '⇧⌘U', 'mail:unread'),
      menu('mail-archive', 'Archive', '⌃⌘A', 'mail:move-one'),
      menu('mail-junk', 'Move to Junk', '⇧⌘J', 'mail:move-one'),
      menu('mail-trash', 'Move to Trash', '⌘⌫', 'mail:move-one'),
      menu('mail-find', 'Find', '⌥⌘F', 'mail:find'),
    ],
  },
  {
    name: 'Calendar, Notes and Reminders',
    local: true,
    list: [
      menu('calendar-new', 'New event', '⌘N', 'calendar:new'),
      menu('calendar-next', 'Next month', '⌘→', 'calendar:step', '1'),
      menu('calendar-last', 'Previous month', '⌘←', 'calendar:step', '-1'),
      menu('calendar-today', 'Go to today', '⌘T', 'calendar:step', '0'),
      menu('notes-new', 'New note', '⌘N', 'notes:new'),
      menu('reminders-new', 'New reminder', '⌘N', 'reminders:new'),
    ],
  },
  {
    name: 'Music and Photos',
    local: true,
    list: [
      menu('music-next', 'Next song', '⌘→', 'music:step', '1'),
      menu('music-last', 'Previous song', '⌘←', 'music:step', '-1'),
      menu('photos-library', 'Library', '⌘1', 'photos:section', 'library'),
      menu('photos-favorites', 'Favorites', '⌘2', 'photos:section', 'favorites'),
    ],
  },
  {
    name: 'Activity, Terminal and Messages',
    local: true,
    list: [
      menu('activity-apps', 'Activity: apps', '⌘1', 'activity:show', 'apps'),
      menu('activity-all', 'Activity: all processes', '⌘2', 'activity:show', 'all'),
      menu('activity-quit', 'Activity: quit what is chosen', '⌥⌘Q', 'activity:ask'),
      menu('activity-find', 'Activity: find', '⌘F', 'activity:find'),
      menu('terminal-clear', 'Terminal: clear', '⌘K', 'terminal:clear'),
      menu('messages-open', 'Messages: open the service', '⌘O', 'messages:start'),
    ],
  },
  {
    name: 'Archives, Screenshot, Player and Phone',
    local: true,
    list: [
      menu('archives-open', 'Archives: open', '⌘O', 'archives:choose'),
      menu('screenshot-save', 'Screenshot: save', '⌘S', 'screenshot:save'),
      menu('screenshot-copy', 'Screenshot: copy the picture', '⇧⌘C', 'screenshot:copy'),
      menu('player-back', 'Player: back 10 seconds', '⌘←', 'player:step', '-10'),
      menu('player-forward', 'Player: forward 10 seconds', '⌘→', 'player:step', '10'),
      menu('phone-add', 'Phone: add a device', '⌘N', 'phone:page', 'add'),
      menu('phone-files', 'Phone: send files', '⌘O', 'phone:pick'),
      menu('phone-clipboard', 'Phone: send the clipboard', '⇧⌘V', 'phone:clip'),
    ],
  },
];

export const shortcuts = shortcutGroups.flatMap(({ list, local }) =>
  list.map((one) => ({
    windows: [],
    mac: [],
    ...one,
    app: local ? one.id.split('-')[0] : null,
  })),
);
const byId = new Map(shortcuts.map((one) => [one.id, one]));
export const findShortcut = (id) => byId.get(id);
