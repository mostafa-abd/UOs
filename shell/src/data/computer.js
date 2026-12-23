import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';

/** Until the computer has answered, nothing is called too heavy for it. */
let memory = Infinity;

/** Memory in GB: of this computer on Universal OS, and of the chosen preview elsewhere. */
export const computerMemory = () => (system ? memory : prefs.memory);

/** Settled as soon as the memory of this computer is known. */
export const computerKnown = system
  ? call('about').then(
      // The system keeps a part for itself, so 8 GB are reported as 7.6.
      ({ memoryKb }) => (memory = memoryKb ? Math.ceil(memoryKb / 1024 ** 2) : Infinity),
      () => {},
    )
  : Promise.resolve();
