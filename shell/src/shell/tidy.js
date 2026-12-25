/** Deletes for good what lies in the Trash for a long time, when the user wants that. */
import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

const tidy = () => {
  const days = Number(prefs.trashAfter);
  if (days) call('storage.tidy', days).catch(() => {});
};

export function initTidy() {
  if (!system) return;
  setTimeout(tidy, 10 * MINUTE);
  setInterval(tidy, DAY);
}
