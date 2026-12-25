/**
 * A window of the shell beside those of real apps. The apps lie above the page, so a window of the
 * shell usually has to cover them when it is used. Only when both keep to zones that do not touch
 * can they stay where they are.
 */
import { call } from '../core/system.js';
import { zones } from './tiling.js';

/** Asking for the zone of one window brings it forward, so this is not done with many. */
const MOST = 3;
const isZone = (name) => Object.hasOwn(zones, name ?? '');

const overlap = ([ax, ay, aw, ah], [bx, by, bw, bh]) =>
  ax + aw > bx + 0.01 && bx + bw > ax + 0.01 && ay + ah > by + 0.01 && by + bh > ay + 0.01;

/** Whether a window of the shell in the zone `tile` leaves all these zones free. */
export const fitsBeside = (tile, others) =>
  isZone(tile) &&
  others.length > 0 &&
  others.every((zone) => isZone(zone) && !overlap(zones[tile], zones[zone]));

/** The zones of these windows, "none" for one without. `isAll` when no others are open. */
export async function zonesOf(here, isAll) {
  if (isAll) return call('windows.zones');
  const found = [];
  if (here.length <= MOST) for (const { id } of here) found.push(await call('windows.zone', id));
  return found;
}
