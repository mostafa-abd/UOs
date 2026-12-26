/** What can be cleaned and what an app takes, without anything of the screen. */
import { groupsOf, isFixed } from './activity.js';
import { appName } from './apps.js';
import { formatBytes } from './home-files.js';
import { shellId } from './store-ids.js';

/** Bytes that leave with an app: { weight, data, support }, as it was chosen. */
export function bytesOf({ weight, data, support }) {
  const { app, data: saved, parts, support: helper } = weight ?? {};
  // Without documents in a Windows program there is no choice, and nothing to count either.
  return (app ?? 0) + (parts ?? 0) + (data ? (saved ?? 0) : 0) + (support ? (helper ?? 0) : 0);
}

/** What to say after an app was removed. */
export function whatWasFreed({ freed, kept, later, problem }, keep) {
  if (problem) return problem;
  if (later) return 'Its data is deleted as soon as Brave is closed.';
  const room = freed
    ? `${formatBytes(freed)} has been freed.`
    : 'All of its data has been deleted.';
  if (kept) return `${freed ? `${room} ` : ''}Its documents are now in ${kept}.`;
  // Without documents there was nothing to keep in a Windows program.
  if (keep && kept === undefined) return 'Its data is still here. Cleaner can delete it later.';
  return room;
}

/** The name of an app that is not installed any more, from what the catalog knows of it. */
function nameOfLeft(id) {
  const name = appName(shellId(`linux-${id}`));
  return name === 'App' ? id.slice(id.lastIndexOf('.') + 1) : name;
}

/**
 * The rows of the Cleaner: { key, name, about, size, safe }. Only what comes back by itself is
 * chosen from the beginning. Everything else is the decision of the user.
 */
export function partsOf({ cache, parts, left, trash }) {
  const about = 'Copies that apps create again when they need them';
  const unused = 'Left behind by an incomplete installation, or by apps that were removed';
  return [
    { key: 'cache', name: 'Temporary files', about, size: cache, safe: true },
    { key: 'parts', name: 'Parts that no app needs', about: unused, size: parts, safe: true },
    ...left.map(({ id, size }) => ({
      key: `left:${id}`,
      name: `Data of ${nameOfLeft(id)}`,
      about: 'The app was removed, and its data was kept',
      size,
    })),
    { key: 'trash', name: 'Trash', about: 'Files that you deleted', size: trash },
  ].filter(({ size }) => size > 0);
}

export const sizeOf = (parts, chosen) =>
  parts.reduce((sum, { key, size }) => sum + (chosen.has(key) ? size : 0), 0);

/** What the computer has to know: { cache, parts, trash, left }. */
export const orderOf = (chosen) => ({
  cache: chosen.has('cache'),
  parts: chosen.has('parts'),
  trash: chosen.has('trash'),
  left: [...chosen].filter((key) => key.startsWith('left:')).map((key) => key.slice(5)),
});

/** Below this there is little to win, and the list should not worry anyone. */
const HEAVY = 50e6;

/** The apps that use the most memory and can be closed. */
export const heaviest = (processes) =>
  groupsOf(processes)
    .filter(({ group, memory }) => !isFixed(group) && group !== 'other' && memory >= HEAVY)
    .sort((a, b) => b.memory - a.memory)
    .slice(0, 5);

/* ---------- Samples ---------- */

export const sampleParts = {
  cache: 1.34e9,
  parts: 6.2e8,
  left: [{ id: 'org.inkscape.Inkscape', size: 8.6e7 }],
  trash: 4.2e8,
  room: 2.13e10,
  disk: 6.4e10,
};
export const sampleWeight = { app: 3.12e8, data: 4.8e7, parts: 1.21e9 };
