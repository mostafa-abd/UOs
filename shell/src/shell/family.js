/** Tells somebody with limits in time that the desktop or an app is going to close. */
import { call, installed, onSystem } from '../core/system.js';
import { isTimeToWarn } from '../data/family.js';
import { loadAccount } from './account.js';
import { notify } from './notifications.js';

/** What the keeper wrote down about this account, or null. */
let limits = null;
export const ownLimits = () => limits;

let onNews = () => {};
/** Calls `tell` when the keeper has counted another minute. */
export const whenCounted = (tell) => (onNews = tell);

let before = null;
const warned = new Set();
let waiting;

function warn({ left, why, apps = {} }) {
  if (isTimeToWarn(left, before)) {
    notify(
      'settings',
      left === 1 ? '1 more minute' : `${left} more minutes`,
      why === 'rest'
        ? 'The computer will then rest. Save your work.'
        : 'The time for today will then end. Save your work.',
    );
  }
  before = left;
  for (const [id, { limit, used }] of Object.entries(apps)) {
    if (!limit || used < limit || warned.has(id)) continue;
    warned.add(id);
    notify(
      'settings',
      'An app closes in a minute',
      'Its time for today has ended. Save your work.',
    );
  }
}

async function look() {
  clearTimeout(waiting);
  limits = await call('family.mine').catch(() => null);
  if (!limits) return;
  warn(limits);
  onNews();
  // Also when two were asked for at the same time.
  clearTimeout(waiting);
  waiting = setTimeout(look, 60_000);
}

/** Only accounts that do not manage the computer can have limits. The others ask nothing. */
export async function initFamily() {
  if (!installed) return;
  const account = await loadAccount();
  if (!account || account.admin !== false) return;
  onSystem('locked', (locked) => {
    clearTimeout(waiting);
    if (!locked) look();
  });
  look();
}
