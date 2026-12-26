/** The Terminal app has windows of its own. It gets to know here what was chosen in the shell. */
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { isPlain } from '../data/font-look.js';
import { useFontPanel } from './font-panel.js';

/** What foot.ini and the app call 10.5 points, as a whole number. */
const SIZE = 11;
const KEYS = ['language', 'reopenApps', 'terminalLook'];

const tell = () =>
  call('terminal.set', {
    language: prefs.language,
    again: prefs.reopenApps,
    look: prefs.terminalLook,
  }).catch(() => {});

export function initTerminalSettings() {
  useFontPanel('terminal', {
    title: 'For all windows of the Terminal',
    // Its letters stand in columns, so there is no other kind.
    isEven: true,
    ...{ least: 8, most: 32, size: SIZE, leastSpacing: 0, takes: ['size', 'spacing', 'color'] },
    read: () => prefs.terminalLook,
    write: (look) => setPref('terminalLook', isPlain(look) ? {} : look),
  });
  if (!system) return;
  tell();
  onPrefChange((key) => KEYS.includes(key) && tell());
}
