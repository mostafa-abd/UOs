import { call, onSystem, system } from '../core/system.js';
import { askSamples, onSamples } from './phone-samples.js';

/** Asks the program behind the shell, which talks to phones. See system/src/phone. */
export const ask = (name, about = {}) =>
  system ? call(`phone.${name}`, about) : askSamples(name, about);

/** Hears { state }, { linked }, { messages }, { open } and the other news of devices. */
export const onNews = (listener) => (system ? onSystem('phone', listener) : onSamples(listener));
