/** The first start of an account: it begins the way that was chosen while installing. */
import { defaults, prefs, setPref } from '../core/prefs.js';
import { installed } from '../core/system.js';
import { settingsFrom } from '../data/first-start.js';
import { languages } from '../data/languages.js';
import { loadAccount } from './account.js';

export async function initFirstStart() {
  if (!installed || prefs.hasStarted) return;
  const account = await loadAccount();
  if (!account) return;
  setPref('hasStarted', true);
  for (const [key, wanted] of Object.entries(settingsFrom(account.start ?? {}, languages)))
    // What the user has changed already stays.
    if (prefs[key] === defaults[key]) setPref(key, wanted);
}
