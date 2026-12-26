/** The recovery key of an encrypted disk, as text. The system makes and checks it: system/src/recovery_key.rs */
import { dateText } from '../core/region.js';

/** For the demo, where there is no disk that it could open. */
export const sampleKey = 'SAMPL-ESAMP-LESAM-PLESA-MPLES-AMPLE-SAMPL-ESAMP';

const lettersOf = (text) => text.toUpperCase().replace(/[^A-Z]/g, '');

/** What is wrong with the last group that somebody typed from paper, or an empty text. */
export function problemWithLastGroup(key, typed) {
  if (!lettersOf(typed)) return 'Write the key down, then type its last group.';
  return lettersOf(typed) === key.split('-').at(-1)
    ? ''
    : 'This is not the last group of the key. Compare it with the key that you wrote down.';
}

/** "2026-12-23" becomes "December 23, 2026". */
export const dayOf = (made) => dateText(new Date(`${made}T12:00`), { dateStyle: 'long' });
