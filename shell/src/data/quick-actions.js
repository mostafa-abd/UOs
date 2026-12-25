/** Things that the search field can do at once: "sleep", "empty trash", "dark mode". */
import { isDark, prefs } from '../core/prefs.js';
import { folders } from './folders.js';

/** [name, symbol, other words, action, value, when]. A name can depend on what is on now. */
const list = [
  ['Lock Screen', 'lock', 'lock', 'lock', ''],
  ['Sleep', 'moon', 'suspend stand by', 'power:sleep', ''],
  ['Restart…', 'power', 'reboot', 'power:ask-restart', ''],
  ['Shut Down…', 'power', 'power off turn off shutdown', 'power:ask-off', ''],
  ['Empty Trash…', 'trash', 'recycle bin delete', 'files:empty-ask', '', () => folders.trash.items.length],
  [() => `Turn ${isDark() ? 'Off' : 'On'} Dark Mode`, 'half', 'appearance theme light night', 'pref:set', () => `theme=${isDark() ? 'light' : 'dark'}`],
  [() => `Turn ${prefs.focus ? 'Off' : 'On'} Focus`, 'moon', 'do not disturb silence notifications', 'pref:toggle', 'focus'],
  [() => `${prefs.reduceGlass ? 'Show' : 'Reduce'} Glass`, 'eye', 'transparency solid', 'pref:toggle', 'reduceGlass'],
  [() => `${prefs.filesHidden ? 'Hide' : 'Show'} Hidden Files`, 'eye', 'dot files secret', 'files:toggle', 'filesHidden'],
  ['Take a Screenshot', 'camera', 'picture of the screen print capture', 'capture:picture', ''],
  ['Picture of a Part of the Screen', 'camera', 'screenshot snip area capture', 'capture:area', ''],
  ['Record the Screen…', 'camera', 'video film capture', 'capture:tools', ''],
  ['Show Desktop', 'desktop', 'hide windows', 'desktop:show', ''],
  ['Mission Control', 'applications', 'all windows task view', 'mission-control', ''],
  ['Force Quit…', 'close', 'end task kill manager', 'force-quit', ''],
  ['New Note', 'compose', 'write', 'notes:new', '', null, 'notes'],
  ['New Event', 'plus', 'calendar appointment meeting', 'calendar:new', '', null, 'calendar'],
  ['New Message', 'compose', 'write mail e-mail', 'mail:compose', '', null, 'mail'],
  ['Connect to Server…', 'server', 'network share smb sftp webdav', 'servers:connect', ''],
  ['Go to Folder…', 'folder', 'path open', 'files:go-to', ''],
]; // prettier-ignore

const now = (value) => (typeof value === 'function' ? value() : value);

/** Every action that makes sense now. `app` is the one whose window has to be open for it. */
export const quickActions = () =>
  list
    .filter(([, , , , , when]) => !when || when())
    .map(([name, symbol, words, action, value, , app]) => ({
      name: now(name),
      symbol,
      words,
      action,
      value: now(value),
      app,
    }));
