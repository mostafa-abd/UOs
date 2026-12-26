/** Asks before the settings go back to how they were. What the user wrote is never part of it. */
import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { onSaveFailure, resetPrefs } from '../core/prefs.js';
import { notify } from './notifications.js';
import { openLayer } from './overlays.js';

const ask = () =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Reset the settings?"><h2>Reset the settings?</h2><p>The appearance, the dock, the widgets and all other choices return to their original state. Your files, notes, reminders, events and apps stay.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('settings:reset')}>Reset</button></div></div>`,
    { dim: true },
  );

export function initReset() {
  registerActions({ 'settings:ask-reset': ask, 'settings:reset': resetPrefs });
  onSaveFailure(() =>
    notify(
      'settings',
      'Your last change was not saved',
      'It will be lost after a restart. Free some space on the disk, and change it again.',
    ),
  );
}
