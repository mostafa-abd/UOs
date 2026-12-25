/** The disks that are plugged in: their rows in Files, their icons on the desktop, and ejecting. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, onSystem } from '../core/system.js';
import { diskIcon, symbol } from '../art/icons.js';
import { diskPath, findDisk, listDisks, setDisks } from '../data/disks.js';
import { setDiskPlaces } from '../data/folders.js';
import { item as menuItem, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, layerIsOpen, openLayer } from '../shell/overlays.js';

/** Numbers of the disks that are being ejected. Their button rests that long. */
const leaving = new Set();
let onChange = () => {};
let onLeave = () => {};

export const placeOfDisk = (id) => `disk-${id}`;
const isReady = ({ state }) => state === 'ready';
const ejecting = ({ server }) => (server ? 'Disconnect' : 'Eject');

/** An open disk is a folder like any other. The others first want a click. */
const target = (disk) =>
  isReady(disk) ? ['files:go', placeOfDisk(disk.id)] : ['disks:open', String(disk.id)];

export const diskRows = (current) =>
  listDisks().map((disk) => {
    const [action, value] = target(disk);
    const icon =
      disk.state === 'locked' ? 'lock' : disk.server ? 'server' : disk.disc ? 'disc' : 'disk';
    const side = {
      action: 'disks:eject',
      value: String(disk.id),
      label: `${ejecting(disk)} ${disk.name}`,
      icon: 'eject',
    };
    return {
      action,
      value,
      name: disk.name,
      icon: symbol(icon),
      selected: value === current,
      ...(leaving.has(disk.id) ? { count: disk.server ? 'Leaving…' : 'Ejecting…' } : { side }),
    };
  });

export const diskButton = (disk) =>
  `<button data-disk="${disk.id}" ${on(...target(disk))}>${diskIcon(disk.disc ? 'disc' : disk.server ? 'server' : 'outside')}<span>${esc(disk.name)}</span></button>`;

export function diskMenu(id) {
  const disk = findDisk(id);
  if (!disk) return null;
  return (
    menuItem('Open', ...target(disk)) +
    (isReady(disk) ? menuItem('Open in New Tab', 'files:open-tab', placeOfDisk(id)) : '') +
    line +
    menuItem(`${ejecting(disk)} “${esc(disk.name)}”`, 'disks:eject', String(id), {
      icon: 'eject',
      disabled: leaving.has(disk.id),
    })
  );
}

/* ---------- Opening ---------- */

const say = (title, text) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${esc(title)}"><span class="way-icon">${symbol('disk')}</span><h2>${esc(title)}</h2><p>${esc(text)}</p><div><button class="primary" ${on('layer:close')}>OK</button></div></div>`,
    { dim: true },
  );

function askPassword({ id, name }) {
  openLayer(
    `<form class="dialog password-dialog glass thick" data-form="disk-password" data-disk="${id}" role="dialog" aria-label="Password for the disk"><span class="way-icon">${symbol('lock')}</span><h2>Unlock “${esc(name)}”</h2><p>This disk is encrypted. Enter its password to open it.</p><input id="disk-password" type="password" aria-label="Password" autocomplete="off" spellcheck="false" required maxlength="512"><label><input type="checkbox" id="disk-show"> Show password</label><div><button type="button" ${on('layer:close')}>Cancel</button><button class="primary">Unlock</button></div></form>`,
    { dim: true },
  );
  $('#disk-password').focus();
}

async function unlock(form) {
  const field = $('#disk-password', form);
  const go = $('.primary', form);
  Object.assign(go, { disabled: true, textContent: 'Unlocking…' });
  try {
    const id = await call('disks.unlock', Number(form.dataset.disk), field.value);
    if (!form.isConnected) return;
    closeLayer();
    await load();
    show(id);
  } catch ({ message }) {
    if (!form.isConnected) return;
    Object.assign(go, { disabled: false, textContent: 'Unlock' });
    $('p', form).textContent = message;
    field.select();
  }
}

/** Shows what is on a disk, or says why that is not possible. */
function show(id) {
  const disk = findDisk(id);
  if (!disk) return;
  if (isReady(disk)) runAction('files:go', placeOfDisk(id));
  else if (disk.note) say(disk.name, disk.note);
}

async function open(id) {
  const disk = findDisk(id);
  if (!disk) return;
  if (disk.state === 'locked') return askPassword(disk);
  if (disk.state === 'broken') return show(id);
  if (disk.state === 'closed') {
    try {
      await call('disks.open', disk.id);
    } catch ({ message }) {
      return say(disk.name, message);
    }
    await load();
  }
  show(id);
}

/* ---------- Ejecting ---------- */

async function eject(id) {
  const disk = findDisk(id);
  if (!disk || leaving.has(disk.id)) return;
  leaving.add(disk.id);
  // Pictures, songs and films of this disk that are open would keep it busy.
  onLeave(diskPath(disk.id));
  onChange();
  // A large file can still be on its way to a slow stick.
  const slow = setTimeout(
    () =>
      notify(
        'files',
        disk.name,
        disk.server
          ? 'Still sending files to the server.'
          : 'Still writing. Leave it plugged in until this is done.',
      ),
    2500,
  );
  try {
    const { disc } = await call('disks.eject', disk.id);
    // Leaving a server needs no word: its row disappears.
    if (!disk.server)
      notify(
        'files',
        disk.name,
        disc ? 'You can take the disc out now.' : 'You can pull it out now.',
      );
  } catch ({ message }) {
    notify('files', disk.name, message);
  }
  clearTimeout(slow);
  leaving.delete(disk.id);
  onChange();
}

/* ---------- News ---------- */

function accept({ disks, lost = [] }) {
  const before = listDisks();
  setDisks(disks);
  for (const { id } of before)
    if (!disks.some((disk) => disk.id === id && isReady(disk))) onLeave(diskPath(id));
  setDiskPlaces(disks.filter(isReady));
  const form = $('[data-form="disk-password"]');
  // While it unlocks, the answer closes the dialog and shows the disk.
  const isUnlocking = $('.primary', form ?? document)?.disabled;
  if (form && layerIsOpen() && !isUnlocking && findDisk(form.dataset.disk)?.state !== 'locked')
    closeLayer();
  for (const disk of disks)
    if (disk.readOnly && disk.note && !before.some(({ id, note }) => id === disk.id && note))
      notify('files', disk.name, disk.note);
  for (const name of lost)
    notify(
      'files',
      name,
      'This disk was pulled out without ejecting it, so files on it can be damaged. Eject it first the next time.',
    );
  onChange();
}

const load = () => call('disks.list').then(accept, () => {});
/** Opens a disk or server that was just connected. */
export const showDisk = (id) => load().then(() => show(id));

/** `changed()` draws the rows again, and `leave(path)` closes what is open from a disk. */
export function initDisks({ changed, leave }) {
  onChange = changed;
  onLeave = leave;
  registerActions({ 'disks:open': open, 'disks:eject': eject });
  document.addEventListener('submit', (event) => {
    if (event.target.dataset.form !== 'disk-password') return;
    event.preventDefault();
    unlock(event.target);
  });
  document.addEventListener('change', ({ target: box }) => {
    if (box.id === 'disk-show') $('#disk-password').type = box.checked ? 'text' : 'password';
  });
  onSystem('disks', accept);
  load();
}
