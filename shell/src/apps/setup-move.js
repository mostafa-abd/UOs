/** The pages of the installer about Windows: its partitions, and the files and programs that stay. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import {
  choose,
  describeProgram,
  fateOf,
  groupsOf,
  isKept,
  isMixed,
  listOf,
  movingFor,
  nameOf,
  partName,
  programNow,
  sampleInside,
  sampleLook,
  sampleSizes,
  windowsIn,
} from '../data/setup-move.js';
import { sizeOf } from '../data/setup.js';
import { symbol } from '../art/icons.js';
import { ask } from './archive-dialogs.js';
import { button, group, heading, row, switchRow, value } from './settings-rows.js';

const fresh = () => ({
  /** What the installer has found on the disk. Null while it looks. */
  looked: null,
  problem: '',
  /** The number of the partition of Windows that was chosen. */
  windows: 0,
  files: {},
  programs: {},
  /** Folders that are open on the page, with what is in them. */
  open: {},
  sizes: {},
  /** While Windows gets its place back. */
  busy: false,
});
let move = fresh();
/** An older question that is still being answered does not count any more. */
let round = 0;
let draw = () => {};
let disk = () => null;
let refresh = () => {};

const about = () => {
  const { id, size, state, removable } = disk();
  return { disk: id, size, state, removable };
};
const windows = () => windowsIn(move.looked).find(({ number }) => number === move.windows);
const list = () => listOf(move.looked, move.windows);
const drive = () => list().from?.drive ?? 'C';

export function forgetMove() {
  move = fresh();
  round += 1;
}

/** Whether the installation can go on with the partition that was chosen. */
export const moveReady = () => Boolean(windows() && !windows().problem && !move.busy);
export const moveAnswers = () => ({ windows: move.windows, moving: movingFor(move) });
export const partsNow = () => move.looked?.parts ?? [];

export async function lookAtWindows() {
  forgetMove();
  const mine = round;
  draw();
  try {
    const looked = system ? await call('install.look', about()) : sampleLook;
    if (mine !== round) return;
    move.looked = looked;
    const all = windowsIn(looked);
    move.windows = (all.find(({ problem }) => !problem) ?? all[0])?.number ?? 0;
    if (!all.length) move.problem = 'No Windows was found on this disk.';
  } catch (error) {
    if (mine !== round) return;
    move.problem = error.message;
  }
  draw();
}

/** One folder after the other, because all of them are on the same disk. */
export async function countSizes(paths = list().files.map(({ from }) => from)) {
  const mine = round;
  for (const path of paths) {
    if (move.sizes[path] || !path.toLowerCase().startsWith(`${drive().toLowerCase()}:\\`)) continue;
    const answer = system
      ? await call('install.size', {
          ...about(),
          windows: move.windows,
          path,
          drive: drive(),
        }).catch(() => null)
      : { bytes: sampleSizes[path] ?? 1e9, count: 12, closed: 0 };
    if (mine !== round) return;
    if (answer) move.sizes[path] = answer;
    draw();
  }
}

/* ---------- The disk ---------- */

/** Every partition with what happens to it, below the choice of the disk. */
export function windowsPart() {
  if (move.busy) return group(value('Windows is getting its place back…', ''));
  if (move.problem) return `<p class="setting-problem" role="alert">${esc(move.problem)}</p>`;
  if (!move.looked) return group(value('Looking at the partitions…', ''));
  const all = windowsIn(move.looked);
  const chosen = windows();
  const choice = (part) =>
    `<button class="setting setup-disk" ${on('move:windows', part.number)} aria-pressed="${part.number === move.windows}"><span>${esc(partName(part))}<small>${sizeOf(part.size)}</small></span>${part.number === move.windows ? symbol('check', 2.6) : ''}</button>`;
  return (
    (all.length > 1 ? heading('Which Windows is replaced?') + group(...all.map(choice)) : '') +
    heading('What happens to each partition') +
    group(
      ...move.looked.parts.map((part) =>
        row(
          esc(partName(part)),
          `<span class="value">${sizeOf(part.size)}</span>`,
          part.kind === 'windows' && part !== chosen ? 'Remains unchanged' : fateOf(part),
        ),
      ),
    ) +
    (chosen?.problem
      ? `<p class="setting-problem" role="alert">${esc(chosen.problem)}</p>`
      : '<p class="setting-note">The page file and the sleep file of Windows are deleted to gain space. Windows creates them again. Until you remove Windows, you can return to it.</p>') +
    (chosen?.back
      ? group(
          row(
            'An earlier installation has changed this disk',
            button('move:back', '', 'Go Back to Windows…'),
            'Windows receives its full space again',
          ),
        )
      : '')
  );
}

async function goBack() {
  const yes = await ask(
    'Go back to Windows?',
    'The old partitions are restored, and the computer starts Windows again. All files of Windows are kept. Everything that was created or changed in Universal OS on this disk is deleted.',
    [
      ['', 'Cancel'],
      ['back', 'Go Back to Windows'],
    ],
    '',
    'setup',
  );
  if (yes !== 'back') return;
  move.busy = true;
  draw();
  let problem = '';
  try {
    if (system) await call('install.back', { ...about(), confirmed: true });
  } catch (error) {
    problem = error.message;
  }
  forgetMove();
  await refresh();
  // The list of the disks was read again, and this has to stay on the page.
  move.problem = problem || 'Windows has its place back. You can restart the computer now.';
  draw();
}

/* ---------- Files ---------- */

const isLoading = (path) => move.open[path] === 'loading';

function fileRow(path, isFolder, depth) {
  const keep = isKept(path, list(), move.files);
  const size = move.sizes[path];
  const facts = [
    size ? sizeOf(size.bytes) : '',
    isMixed(path, move.files) ? 'Only a part of it is kept' : '',
    size?.closed ? `${size.closed} files can only be opened by Windows` : '',
  ].filter(Boolean);
  const open = isFolder
    ? `<button class="text-button" ${on('move:open', path)} aria-expanded="${Boolean(move.open[path])}" aria-label="${esc(nameOf(path))}">${move.open[path] ? 'Close' : 'Open'}</button>`
    : '';
  const own = `<div class="setting setup-path" style="--depth:${depth}"><span><bdi>${esc(nameOf(path))}</bdi>${facts.length ? `<small>${facts.map(esc).join(' · ')}</small>` : ''}</span>${open}<button class="switch" role="switch" aria-checked="${keep}" aria-label="${esc(nameOf(path))}" ${on('move:file', path)}><i></i></button></div>`;
  const inside = move.open[path];
  if (!inside) return [own];
  if (isLoading(path)) return [own, value('Opening the folder…', '')];
  return [
    own,
    ...inside.items.flatMap((item) => fileRow(item.from, item.folder, depth + 1)),
    inside.more ? value(`${inside.more} more items follow the choice of the folder`, '') : '',
    inside.items.length ? '' : value('This folder is empty', ''),
  ];
}

const closedFiles = () => Object.values(move.sizes).reduce((sum, { closed }) => sum + closed, 0);

/** Everything that is kept, as far as its size is known. */
const keptBytes = () =>
  list().files.reduce(
    (sum, { from }) =>
      sum + (isKept(from, list(), move.files) ? (move.sizes[from]?.bytes ?? 0) : 0),
    0,
  );

export const movePages = {
  files: () => ({
    title: 'Files That You Keep',
    text: 'Everything is kept unless you switch it off. After the first start, these files are moved to your home folder.',
    html:
      groupsOf(list())
        .map(
          ([title, files]) =>
            heading(esc(title)) + group(...files.flatMap(({ from }) => fileRow(from, true, 0))),
        )
        .join('') +
      group(value('Kept in total', sizeOf(keptBytes()))) +
      (closedFiles()
        ? '<p class="setting-note">Some files are stored only on the internet, for example in OneDrive, or in a form that only Windows can open. Start Windows, download them there, and then start this installer again. Otherwise they are not moved.</p>'
        : '') +
      '<p class="setting-note">What you switch off remains in Windows for now, and is deleted when you remove Windows at the end.</p>',
    next: 'Continue',
  }),

  programs: () => {
    const { programs } = list();
    const hasPackage = Boolean(move.looked?.package);
    return {
      title: 'Programs That You Keep',
      text: 'For each program, choose whether it is kept, and whether its data is kept.',
      html:
        (hasPackage
          ? ''
          : '<p class="setting-note">Sign-ins cannot be moved in this way, because only Windows itself can open them. To keep them, start Windows, run “Move to Universal OS” there, and then start this installer again.</p>') +
        (programs.length > 1
          ? `<div class="setting-end">${button('move:all', 'no', 'Keep None')}${button('move:all', 'yes', 'Keep All')}</div>`
          : '') +
        (programs.length
          ? programs.map(programRows).join('')
          : group(value('No program was found', ''))),
      next: 'Continue',
    };
  },
};

function programRows(program) {
  const { keep, data } = programNow(program, move.programs);
  const name = esc(program.name);
  return group(
    switchRow(name, keep, on('move:program', program.id), esc(describeProgram(program))),
    keep
      ? switchRow(
          'Keep its data',
          data,
          on('move:data', program.id),
          'Settings and everything that you saved in it',
        )
      : '',
  );
}

async function openFolder(path) {
  if (move.open[path]) {
    delete move.open[path];
    return draw();
  }
  const mine = round;
  move.open[path] = 'loading';
  draw();
  const question = { ...about(), windows: move.windows, path, drive: drive() };
  const inside = system
    ? await call('install.inside', question).catch(() => ({ items: [], more: 0 }))
    : sampleInside(path);
  if (mine !== round || !isLoading(path)) return;
  move.open[path] = inside;
  draw();
}

function setProgram(id, change) {
  const program = list().programs.find((one) => one.id === id);
  if (!program) return;
  move.programs[id] = { ...programNow(program, move.programs), ...change };
  draw();
}

/** `change` draws the window, `chosen` gives the disk, and `again` reads the disks again. */
export function initMove(change, chosen, again) {
  [draw, disk, refresh] = [change, chosen, again];
  registerActions({
    'move:windows': (number) => {
      Object.assign(move, {
        windows: Number(number),
        files: {},
        programs: {},
        open: {},
        sizes: {},
      });
      draw();
    },
    'move:back': goBack,
    'move:open': openFolder,
    'move:file': (path) => {
      move.files = choose(move.files, path, !isKept(path, list(), move.files));
      draw();
    },
    'move:program': (id) => {
      const program = list().programs.find((one) => one.id === id);
      if (program) setProgram(id, { keep: !programNow(program, move.programs).keep });
    },
    'move:data': (id) => {
      const program = list().programs.find((one) => one.id === id);
      if (program) setProgram(id, { data: !programNow(program, move.programs).data });
    },
    'move:all': (answer) => {
      for (const { id } of list().programs)
        move.programs[id] = { keep: answer === 'yes', data: answer === 'yes' };
      draw();
    },
  });
}
