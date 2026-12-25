/** Starts the small helpers of every day, each in a module of its own. */
import { initRunDialog } from './run-dialog.js';
import { initSnap } from './snap.js';

export function initHelpers() {
  initSnap();
  initRunDialog();
}
