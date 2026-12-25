/** The user of an installed system, as the keeper knows them. */
import { call, installed } from '../core/system.js';

/** { user, name, encrypted, locked, wait }, or null before the first answer. */
let account = null;
export const knownAccount = () => account;

export async function loadAccount() {
  if (installed) account = await call('account.state').catch(() => account);
  return account;
}

/** Two letters for the picture of the user. */
export const initialsOf = (name) =>
  name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => [...word][0].toUpperCase())
    .join('') || 'U';

const FIRST = 1000;
/** Everybody has another color. The locked screen follows the same rule, see crowd.rs. */
export const hueOfPerson = (uid = FIRST) => (140 + (uid - FIRST) * 67) % 360;
