import { status, system } from '../core/system.js';

/** Whether the keyboard has a light of its own. The preview shows its slider too. */
export const hasKeyLight = () => !system || status()?.keyLight != null;
