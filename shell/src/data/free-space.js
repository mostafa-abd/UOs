/** How much room is left on the disk of a folder. The status bar of Files says it. */
import { isFresh } from '../core/fresh.js';
import { call, system } from '../core/system.js';
import { diskOf, folders } from './folders.js';
import { formatBytes } from './home-files.js';

/** By disk: { room, time }. The system disk has no number. */
const known = new Map();
const FRESH = 15_000;
/** The disk of a computer that is only a page in a browser. */
const SAMPLE = { free: 61e9, total: 128e9 };
let onNews = () => {};
export const onFreeSpace = (listener) => (onNews = listener);

const isReal = (place) => system && (folders[place]?.path !== undefined || place === 'trash');

/** The room on the disk of a place in bytes, { free, total }, or null while nobody knows it. */
export function roomOn(place) {
  if (!system && place === 'home') return SAMPLE;
  if (!isReal(place)) return null;
  const id = diskOf(place)?.id ?? '';
  const old = known.get(id);
  if (!isFresh(old?.time, FRESH)) {
    known.set(id, { room: old?.room ?? null, time: Date.now() });
    call('files.space', place === 'trash' ? '' : folders[place].path).then(
      // Some servers do not say how much room they have.
      (room) => {
        const isNew = known.get(id)?.room?.free !== room?.free;
        known.set(id, { room, time: Date.now() });
        if (isNew) onNews();
      },
      () => {},
    );
  }
  return old?.room ?? null;
}

export function freeOn(place) {
  const room = isReal(place) && roomOn(place);
  return room ? `${formatBytes(room.free)} free` : '';
}
/** After a change that can need much room, the next look asks again. */
export const spaceChanged = () => known.forEach((one) => (one.time = 0));
