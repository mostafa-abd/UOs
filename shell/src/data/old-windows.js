/**
 * The old Windows that still lies on the disk, in words for people. The keeper (windows.rs there)
 * says how things stand, and it decides alone whether Windows may go.
 */
import { numberText } from '../core/region.js';

/** Why Windows cannot be removed yet, or nothing. */
export function whyNot({ state, moved, ready, compare }) {
  if (state === 'erasing' || ready) return '';
  if (!moved) return 'Some of the items that you keep are not in place yet';
  if (compare?.running) return 'The files are still being compared';
  if (compare?.problems?.length)
    return 'Some files are missing at their new location, or are different there';
  return 'Every file must be compared first';
}

/** What the last comparison has found. */
export function comparedText(compare) {
  if (!compare || compare.running) return '';
  if (compare.error) return compare.error;
  const { compared, files, stopped } = compare;
  if (!Number.isInteger(files)) return '';
  const [done, all] = [numberText(compared), numberText(files)];
  if (stopped) return `The comparison was stopped after ${done} of ${all} files`;
  return `${done} of ${all} files were compared and are correct`;
}

export const percentOf = ({ done = 0, all = 0 } = {}) =>
  all > 0 ? Math.min(100, Math.floor((done / all) * 100)) : 0;

/** What the keeper needs to be sure that the page has shown the right partition. */
export const requestOf = ({ part, serial, size }, password) => ({ part, serial, size, password });

export const sampleOld = {
  state: 'waiting',
  drive: 'C',
  part: 'sample',
  serial: '01D7AAAAAABBCCDD',
  size: 86e9,
  start: 52e6,
  moved: true,
  open: [],
  openCount: 0,
  back: true,
  ready: false,
  compare: null,
};
