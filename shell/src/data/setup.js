/** The questions of the installer and what follows from the answers. Nothing here changes a disk. */

const allSteps = [
  'language',
  'keyboard',
  'access',
  'fit',
  'network',
  'disk',
  'user',
  'key',
  'summary',
];
/** The recovery key opens an encrypted disk, so without encryption there is none. */
export const stepsFor = ({ encrypt }) => allSteps.filter((step) => encrypt || step !== 'key');

/** The same limits as in the installer itself: system/src/bin/universal-os-installer/request.rs */
export const SHORTEST_PASSWORD = 8;
const LONGEST_PASSWORD = 128;

/** What the installer does right now, in words for people. */
export const work = {
  check: 'Looking at the disk once more',
  divide: 'Dividing the disk',
  encrypt: 'Encrypting the disk',
  format: 'Preparing the disk',
  copy: 'Copying the system',
  settle: 'Setting up your account',
  start: 'Preparing the start of the computer',
  updates: 'Looking for updates and drivers, and downloading them',
  renew: 'Putting in the updates and drivers',
  finish: 'Finishing',
};

export const sizeOf = (bytes) =>
  bytes >= 1e12
    ? `${(bytes / 1e12).toFixed(1).replace('.0', '')} TB`
    : `${Math.round(bytes / 1e9)} GB`;

/** "Mona Adel" becomes "mona". Letters that an account name cannot have are left out. */
export function suggestUser(name) {
  const plain = name
    .normalize('NFD')
    .toLowerCase()
    .replace(/[^a-z0-9 -]/g, '')
    .trim();
  return (plain.split(/[ -]+/)[0] ?? '').replace(/^[0-9]+/, '').slice(0, 31);
}

/** The first thing that is wrong with these answers, or an empty text. */
export function problemWith({ name, user, password, again, host }) {
  if (!name.trim()) return 'Enter your name.';
  if (/[:,=\\"]/.test(name) || name.trim().length > 64)
    return 'The name is too long or has a sign that cannot be used.';
  if (!/^[a-z]([a-z0-9-]{0,29}[a-z0-9])?$/.test(user))
    return 'The account name needs small English letters and numbers, and begins with a letter.';
  if (['root', 'live', 'guest'].includes(user)) return 'This account name belongs to the system.';
  if (!/^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/.test(host))
    return 'The computer name needs small English letters, numbers and dashes.';
  return problemWithPassword(password, again);
}

export function problemWithPassword(password, again) {
  if (password.length < SHORTEST_PASSWORD)
    return `The password needs at least ${SHORTEST_PASSWORD} letters.`;
  // The question at the start of the computer knows no other letters.
  if (!/^[ -~]*$/.test(password) || password.length > LONGEST_PASSWORD)
    return 'Use only English letters, numbers and signs in the password. It is also asked before the system starts, where other letters cannot be typed.';
  if (password !== again) return 'The two passwords are not the same.';
  return '';
}

const listOf = (names) => new Intl.ListFormat('en').format(names);
export const isEmpty = ({ contents }) => contents.length === 1 && contents[0] === 'Empty';

/** What is on a disk, in a few words. */
export const describeDisk = (disk) =>
  isEmpty(disk)
    ? 'Empty'
    : `Has ${listOf(disk.contents).replace(/^An? /, (word) => word.toLowerCase())}`;

/** What happens to the disk, in clear words, before anything happens. */
export function warningFor(disk, mode) {
  const name = `${disk.model}, ${sizeOf(disk.size)}`;
  if (mode === 'beside')
    return {
      title: 'The free space of this disk will be used',
      text: `Universal OS goes into ${sizeOf(disk.beside.free)} of free space on ${name}. What is there now stays: ${listOf(disk.contents)}. Make a copy of important files first anyway.`,
      confirm: 'I have a copy of my important files',
      button: 'Install',
    };
  return {
    title: 'Everything on this disk will be erased',
    text: isEmpty(disk)
      ? `${name}. It looks empty, but it can hold something that this system does not know.`
      : `${name}. You will lose: ${listOf(disk.contents)}, with all files and programs. Nobody can bring them back.`,
    confirm: 'I understand that everything on this disk will be erased',
    button: 'Erase and Install',
  };
}

/** What the installer gets. It checks everything again by itself. */
export const requestFor = (answers, disk, layouts) => ({
  disk: disk.id,
  size: disk.size,
  state: disk.state,
  removable: disk.removable,
  mode: answers.mode,
  confirmed: answers.confirmed,
  name: answers.name.trim(),
  user: answers.user,
  password: answers.password,
  encrypt: answers.encrypt,
  key: answers.encrypt ? answers.key : null,
  zone: answers.zone,
  layouts,
  language: answers.language,
  region: answers.region,
  helps: answers.helps,
  // Without a network there is nothing to load.
  updates: Boolean(answers.updates && answers.online),
  host: answers.host,
});

/** How the computer is connected right now, for the page about the network. */
export function describeNetwork(network) {
  if (!network) return { state: 'Looking…', online: false };
  if (network.wired) return { state: 'Connected with a cable', online: true };
  if (network.name) return { state: `Connected to “${network.name}”`, online: true };
  return { state: 'Not connected', online: false };
}

/** What became of the updates, for the last page. */
export const updateNews = {
  new: 'The newest updates and drivers are in it already.',
  none: 'There were no newer updates.',
  later: 'The updates were not loaded. They come by themselves after the start.',
};

export const sampleNetworks = [
  { name: 'Sample Home', signal: 82, secured: true },
  { name: 'Sample Café', signal: 47, secured: false },
];

/** Disks for the browser and the test app, where nothing can be installed. */
export const sampleDisks = [
  {
    id: 'sample-1',
    size: 512e9,
    state: 'sample',
    model: 'Sample SSD',
    name: 'nvme0n1',
    removable: false,
    contents: ['Windows', 'Files'],
    problem: null,
    bitlocker: false,
    beside: { free: 120e9 },
  },
  {
    id: 'sample-2',
    size: 1e12,
    state: 'sample',
    model: 'Sample Hard Disk',
    name: 'sda',
    removable: false,
    contents: ['Empty'],
    problem: null,
    bitlocker: false,
    beside: { problem: 'This disk has no EFI partition to start from' },
  },
  {
    id: 'sample-3',
    size: 32e9,
    state: 'sample',
    model: 'Sample USB Stick',
    name: 'sdb',
    removable: true,
    contents: ['Files'],
    problem: 'Universal OS is running from this disk',
    bitlocker: false,
    beside: {
      problem: 'This disk has an old kind of partition table. It can only be erased as a whole',
    },
  },
];
