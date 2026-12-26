/** Starts the small helpers of every day, each in a module of its own. */
import { initFocus } from './focus.js';
import { initInsertPanel } from './insert-panel.js';
import { initLastField } from './last-field.js';
import { initMixer } from './mixer.js';
import { initReplace } from './replace.js';
import { initRunDialog } from './run-dialog.js';
import { initSaver } from './saver.js';
import { initScreenTools } from './screen-tools.js';
import { initSnap } from './snap.js';
import { initSpelling } from './spelling.js';
import { initWallpaperTime } from './wallpaper-time.js';
import { initWindowKeys } from './window-keys.js';

export function initHelpers() {
  initSnap();
  initWindowKeys();
  initFocus();
  initLastField();
  initMixer();
  initRunDialog();
  initInsertPanel();
  initReplace();
  initSpelling();
  initScreenTools();
  initWallpaperTime();
  initSaver();
}
