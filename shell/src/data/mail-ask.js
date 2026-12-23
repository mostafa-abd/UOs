import { call, system } from '../core/system.js';
import { askSamples } from './mail-samples.js';

/** Asks the program behind the shell, which talks to the mail servers. See system/src/mail. */
export const ask = (name, about = {}) =>
  system ? call(`mail.${name}`, about) : askSamples(name, about);
