/** How much is in folders. That takes a walk through all of it, so it is only done when asked. */
import { isFresh } from '../core/fresh.js';
import { call, system } from '../core/system.js';
import { folders } from './folders.js';

/** Paths with { bytes, time }. */
const known = new Map();
const waiting = [];
let isBusy = false;
const listeners = [];
/** A size is looked up again after this time. */
const FRESH = 120_000;

export const onFolderSize = (listener) => listeners.push(listener);

const sampleSize = ({ target }) =>
  folders[target]?.items.reduce(
    (sum, item) => sum + (item.kind === 'folder' ? 0 : (item.bytes ?? 0)),
    0,
  ) ?? null;

/** In bytes, or null while it is not known. */
export function sizeOfFolder(item) {
  if (!system) return item.asked ? sampleSize(item) : null;
  return known.get(item.path)?.bytes ?? null;
}

async function work() {
  if (isBusy) return;
  isBusy = true;
  // One after the other, so that an old disk is not asked for everything at once.
  while (waiting.length) {
    const path = waiting.shift();
    const bytes = await call('files.size', path).catch(() => null);
    known.set(path, { bytes, time: Date.now() });
    listeners.forEach((listener) => listener());
  }
  isBusy = false;
}

/** Looks up the sizes of these folders, those first that were asked for last. */
export function wantSizes(items) {
  const wanted = items.filter(({ kind, alias }) => kind === 'folder' && !alias);
  if (!system) return wanted.forEach((item) => (item.asked = true));
  for (const { path } of [...wanted].reverse()) {
    const old = known.get(path);
    if (waiting.includes(path) || isFresh(old?.time, FRESH)) continue;
    known.set(path, { bytes: old?.bytes ?? null, time: Date.now() });
    waiting.unshift(path);
  }
  work();
}
