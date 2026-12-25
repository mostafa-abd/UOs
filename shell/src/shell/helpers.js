/** Starts the small helpers of every day, each in a module of its own. */
import { initFocus } from './focus.js';
import { initInsertPanel } from './insert-panel.js';
import { initMixer } from './mixer.js';
import { initRunDialog } from './run-dialog.js';
import { initSnap } from './snap.js';

export function initHelpers() {
  initSnap();
  initFocus();
  initMixer();
  initRunDialog();
  initInsertPanel();
}
