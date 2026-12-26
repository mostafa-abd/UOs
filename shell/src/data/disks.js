/**
 * Disks that are plugged in: USB sticks, external disks, memory cards and discs. The computer
 * says which there are, see system/src/disks.rs. In a browser there are none.
 *
 * A disk is { id, name, size, state, note, disc, image, inside, root, readOnly }. An `image` is a file
 * that is shown as a disk, and `inside` a drive of Windows for files inside the computer. `state` is 'ready', 'opening',
 * 'locked' (it wants a password), 'closed' (a click opens it) or 'broken', and `note` says why.
 */
let disks = [];

export const setDisks = (next) => (disks = next);
export const listDisks = () => disks;
export const findDisk = (id) => disks.find((disk) => String(disk.id) === String(id)) ?? null;

/** What the paths of all files on a disk begin with. No path in the home folder starts like it. */
export const diskPath = (id) => `/disk:${id}`;
/** The disk that a path is on, or null in the home folder. */
export function diskAt(path) {
  const id = path?.match(/^\/disk:(\d+)(?:\/|$)/)?.[1];
  return id ? findDisk(id) : null;
}
