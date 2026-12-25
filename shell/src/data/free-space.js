/** How much room is left on the disk of a folder. The status bar of Files says it. */
import { call, system } from '../core/system.js';
import { diskOf, folders } from './folders.js';
import { formatBytes } from './home-files.js';

/** By disk: { free, time }. The system disk has no number. */
const known = new Map();
const FRESH = 15_000;
let onNews = () => {};
export const onFreeSpace = (listener) => (onNews = listener);

const isReal = (place) => system && (folders[place]?.path !== undefined || place === 'trash');

export function freeOn(place) {
  if (!isReal(place)) return '';
  const id = diskOf(place)?.id ?? '';
  const old = known.get(id);
  if (!old || Date.now() - old.time > FRESH) {
    known.set(id, { free: old?.free, time: Date.now() });
    call('files.space', place === 'trash' ? '' : folders[place].path).then(
      ({ free }) => {
        const isNew = known.get(id)?.free !== free;
        known.set(id, { free, time: Date.now() });
        if (isNew) onNews();
      },
      () => {},
    );
  }
  return old?.free == null ? '' : `${formatBytes(old.free)} free`;
}
/** After a change that can need much room, the next look asks again. */
export const spaceChanged = () => known.forEach((one) => (one.time = 0));
