/** Another icon for files and folders, disks and apps, see icon-dialog.js. */
import { registerActions } from '../core/actions.js';
import { diskIcon } from '../art/icons.js';
import { appLook, diskLookIcon } from '../art/look-icons.js';
import { appName, firstIcon, plainName } from '../data/apps.js';
import { diskLook, ownLook, setAppLook, setDiskLook, SYSTEM_DISK } from '../data/app-looks.js';
import { findDisk } from '../data/disks.js';
import { diskOf, findItem, holderOf, placeOf, setLook } from '../data/folders.js';
import { drawable, readLook } from '../data/looks.js';
import { item as menuItem } from '../shell/menu.js';
import { askLook, initIconDialog, lookOfPicture } from './icon-dialog.js';
import { smallPicture } from './previews.js';

/* ---------- Disks ---------- */

/** The disk of the system is not in the list of disks. */
const kindOfDisk = (disk) =>
  !disk ? 'inside' : disk.disc || disk.image ? 'disc' : disk.server ? 'server' : 'outside';
const drawDisk = (disk, text) => {
  const look = readLook(text);
  const first = () => diskIcon(kindOfDisk(disk));
  return look ? diskLookIcon(drawable(look), first, kindOfDisk(disk)) : first();
};
/** The icon of a disk. Without one it is that of the system. */
export const diskPicture = (disk) =>
  drawDisk(disk, diskLook(disk?.key ?? (disk ? '' : SYSTEM_DISK)));

async function askDisk(id) {
  const disk = id === SYSTEM_DISK ? null : findDisk(id);
  const key = disk ? disk.key : SYSTEM_DISK;
  if (!key) return;
  const look = await askLook({
    title: `Icon of “${disk?.name ?? 'System Disk'}”`,
    look: readLook(diskLook(key)),
    draw: (text) => drawDisk(disk, text),
  });
  if (look !== null) setDiskLook(key, { look });
}

export const diskIconRow = (id, disk) =>
  menuItem('Change Icon…', 'disks:icon', String(id), {
    icon: 'album',
    disabled: Boolean(disk) && !disk.key,
  });

/* ---------- Apps ---------- */

const drawApp = (id, text) => {
  const look = readLook(text);
  const first = (color) => firstIcon(id, color);
  return look ? appLook(drawable(look), first) : first();
};

async function askApp(id) {
  if (!appName(id)) return;
  const look = await askLook({
    title: `Icon of “${plainName(id)}”`,
    look: readLook(ownLook(id)),
    draw: (text) => drawApp(id, text),
    forApp: true,
  });
  if (look !== null) setAppLook(id, { look });
}

/* ---------- Files and folders ---------- */

/** What is in the Trash and on a disk for reading keeps its icon. */
const canChange = (ref) =>
  Boolean(findItem(ref)) && placeOf(ref) !== 'trash' && !diskOf(holderOf(ref))?.readOnly;

export const iconRow = (ref, refs) =>
  menuItem('Change Icon…', 'files:icon', ref, { icon: 'album', disabled: !refs.every(canChange) });

/**
 * `targets(ref)` is what is chosen along with an item, and `changeAll` changes several, as in
 * files.js.
 */
export function initIcons({ targets, changeAll, after }) {
  initIconDialog();
  const dress = (refs, look) =>
    changeAll(refs, (ref, batch) => setLook(ref, look, batch), '', 'Icon Change').then(after(refs));

  async function askFiles(ref) {
    const refs = targets(ref).filter(canChange);
    const item = findItem(ref);
    if (!refs.length) return;
    if (item.kind === 'app') return askApp(item.target);
    const look = await askLook({
      title: refs.length > 1 ? `Icon of ${refs.length} Items` : `Icon of “${item.name}”`,
      look: readLook(item.look),
      draw: (text) => smallPicture({ ...item, look: text }),
      forApp: item.kind === 'launcher',
    });
    if (look !== null) dress(refs, look);
  }

  /** A picture that was dropped on the icon in Get Info. */
  async function takePicture(ref, picture) {
    const item = findItem(picture);
    if (canChange(ref) && item?.kind === 'picture')
      dress([ref], await lookOfPicture(item, findItem(ref).kind === 'launcher'));
  }

  registerActions({
    'files:icon': askFiles,
    'app:icon': askApp,
    'disks:icon': askDisk,
    'files:first-icon': (ref) => dress(targets(ref).filter(canChange), null),
  });
  return { takePicture };
}
