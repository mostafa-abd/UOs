/** The words for the parts of the computer. The bridge judges them (system/src/drivers.rs). */
import { listed } from '../core/language.js';

const KINDS = {
  graphics: ['Graphics', 'screen', '#0a84ff'],
  wifi: ['Wi-Fi', 'wifi', '#0a84ff'],
  wired: ['Cable network', 'net', '#0a84ff'],
  bluetooth: ['Bluetooth', 'bt', '#0a84ff'],
  sound: ['Sound', 'snd', '#ff2d55'],
  camera: ['Camera', 'cam', '#30b0c7'],
  touchpad: ['Touchpad', 'mouse', '#8e8e93'],
  touchscreen: ['Touchscreen', 'screen', '#8e8e93'],
  mouse: ['Mouse', 'mouse', '#8e8e93'],
  keyboard: ['Keyboard', 'keys', '#8e8e93'],
  tablet: ['Drawing tablet', 'mouse', '#8e8e93'],
  gamepad: ['Game controller', 'game', '#5e5ce6'],
  fingerprint: ['Fingerprint reader', 'finger', '#ff9f0a'],
  printer: ['Printer', 'printer', '#5ac8fa'],
  card: ['Card reader', 'chip', '#8e8e93'],
  storage: ['Disk controller', 'chip', '#8e8e93'],
};

const FIX = 'Fix';
/** For each reason: the state in short, a sentence, and what the button says. */
const WHY = {
  firmware: [
    'Needs a file',
    'The driver is installed. A file that the part itself loads is missing.',
    FIX,
  ],
  broadcom: [
    'Needs a driver',
    'Broadcom has a driver for this. It is not open source, so the decision is yours.',
    'Install…',
  ],
  b43: [
    'Needs a file',
    'Its file may not be redistributed. It is downloaded from a public archive if you agree.',
    'Install…',
  ],
  nvidia: [
    'Better driver available',
    'With the free driver, the processor draws the desktop. With the driver from NVIDIA, the card does. It is not open source, so the decision is yours.',
    'Install…',
  ],
  'nvidia-old': [
    'Works, without acceleration',
    'NVIDIA has ended the drivers for this card, and the last one is not compatible with this system. The processor draws the desktop.',
  ],
  'nvidia-new': [
    'Works, without acceleration',
    'This card is newer than the driver of Debian 13. The processor draws the desktop.',
  ],
  kernel: [
    'Needs a newer kernel',
    'This part is newer than the system. A newer kernel from Debian supports it.',
    FIX,
  ],
  refused: [
    'Blocked by Secure Boot',
    'The computer does not accept the new driver yet. The steps are above.',
  ],
  restart: ['Starts next time', 'Its new driver will be used after a restart.'],
  camera: [
    'Needs a program',
    'The picture of this camera is made by a program, which is still missing.',
    FIX,
  ],
  libcamera: [
    'Works',
    'Apps must request this camera from the system. Some older apps do not find it.',
  ],
  off: ['Off', 'It is turned off.', 'Turn On'],
  switch: [
    'Off',
    'A switch or key of the computer turned it off. Look for a key with an airplane or an antenna.',
  ],
  muted: ['No sound', 'The sound is turned off.', 'Turn On'],
  'no-output': [
    'No sound',
    'The card works, but no speaker or headphones were found.',
    'Try Again',
  ],
  printing: ['Needs a program', 'Support for printers is not installed yet.', 'Install…'],
  fingerprint: [
    'Not used yet',
    'Linux recognizes this reader. Universal OS does not support unlocking with a fingerprint yet.',
  ],
  'fingerprint-unknown': ['No driver exists', 'No one has made an open driver for this reader.'],
  'no-firmware': ['No driver exists', 'Its driver requires a file that Debian does not have.'],
  stuck: [
    'Does not respond',
    'There is a driver, but the part does not respond. Shut down, wait ten seconds and start again.',
  ],
  unknown: ['No driver exists', 'No driver in Linux supports this part yet.'],
};
const TONES = { works: 'good', better: 'warn', needs: 'bad', none: 'soft' };

/** Everything a row of the pane shows. The texts are plain, not HTML. */
export function describePart(part, { kernel = '', restart = false } = {}) {
  const [kind, glyph, color] = KINDS[part.kind] ?? [part.kind, 'chip', '#8e8e93'];
  // What did not answer before a restart is not judged yet.
  const why = restart && part.why === 'stuck' ? 'restart' : part.why;
  const [state, reason, go] = WHY[why] ?? ['Works', ''];
  const works = part.why === 'firmware' && part.state === 'better';
  const version = part.version ?? (kernel && `Linux ${kernel.split(/[-+]/)[0]}`);
  return {
    kind,
    glyph,
    color,
    name: part.name || kind,
    state: works ? 'Works, with possible improvements' : state,
    tone: state === 'Works, without acceleration' ? 'soft' : TONES[part.state],
    reason: works
      ? 'A file from its manufacturer is missing. The device works better with it.'
      : reason,
    driver: part.driver ? [part.driver, version].filter(Boolean).join(' · ') : '',
    go: part.remedy ? (go ?? FIX) : null,
  };
}

/** One line for the top of the pane. */
export function summary(parts) {
  const count = (state) => parts.filter((part) => part.state === state).length;
  const needs = count('needs');
  const some = (n, one, many) => (n === 1 ? `1 part ${one}` : `${n} parts ${many}`);
  if (needs) return some(needs, 'requires something', 'require something');
  if (count('better')) return some(count('better'), 'can be improved', 'can be improved');
  if (count('none')) return some(count('none'), 'has no driver', 'have no driver');
  return 'Everything works';
}

/** Each remedy once. `asks` are those that the user has to agree to. */
export function remediesOf(parts) {
  const all = new Map();
  for (const { remedy, asks, megabytes } of parts)
    if (remedy) all.set(remedy, { remedy, asks, megabytes });
  return [...all.values()];
}

const NAMES = {
  kernel: 'a newer kernel',
  broadcom: 'the driver of Broadcom',
  b43: 'the firmware of Broadcom',
  b43legacy: 'the firmware of Broadcom',
  nvidia: 'the driver of NVIDIA',
  camera: 'support for this camera',
  printing: 'support for printers',
};
export const remedyName = (remedy) =>
  NAMES[remedy] ?? (remedy.includes(':') ? `firmware (${remedy.split(':')[1]})` : remedy);

/** The question before something that is not free, or large, is installed. */
export function question(remedies) {
  const list = listed([...new Set(remedies.map(({ remedy }) => remedyName(remedy)))]);
  const size = remedies.reduce((sum, { megabytes }) => sum + (megabytes ?? 0), 0);
  const closed = remedies.some(({ remedy }) =>
    ['broadcom', 'b43', 'b43legacy', 'nvidia'].includes(remedy),
  );
  return {
    title: `Install ${list}?`,
    text: [
      closed ? 'It is not open source. Only its manufacturer knows what it contains.' : '',
      `About ${size} MB are downloaded from Debian.`,
      'The current system is kept. If the desktop does not start after a restart, the computer returns to it automatically.',
    ]
      .filter(Boolean)
      .join(' '),
  };
}

const STEPS = {
  check: 'Checking the computer…',
  download: 'Downloading…',
  keep: 'Keeping the current version…',
  install: 'Installing…',
  look: 'Searching for new firmware…',
  firmware: 'Installing firmware. Do not turn off the computer…',
};
export const stepName = (step) => STEPS[step] ?? 'Working…';

/** What to do on the blue screen that comes before the system. */
export const keySteps = [
  'Restart. A blue screen with the title “Perform MOK management” appears before the system starts.',
  'Press any key within ten seconds.',
  'Choose “Enroll MOK”, then “Continue”, then “Yes”.',
  'Type the code below and press Enter. The code stays hidden while you type.',
  'Choose “Reboot”.',
];

const WHERE = 'Open System Settings › Drivers.';

/**
 * What the user should hear without opening the pane: { key, title, text }. Each is said once,
 * so `told` holds the keys of those that were.
 */
export function newsOf({ parts, work }, told) {
  if (!work || work.running) return [];
  const news = (work.failed ?? []).map((remedy) => ({
    key: `failed ${remedy}`,
    title: 'The new drivers were removed again',
    text: `The desktop did not start with ${remedyName(remedy)}. The previous system is in use again.`,
  }));
  if (work.needsKey)
    news.push({
      key: 'key',
      title: 'One step for the new drivers',
      text: `Secure Boot does not recognize them yet. ${WHERE}`,
    });
  else if (work.restart)
    news.push({
      key: `restart ${(work.done ?? []).join(' ')}`,
      title: 'New drivers are ready',
      text: 'They will be used after a restart.',
    });
  // The one question for a driver that is not free. It is not asked again.
  for (const { remedy, asks, name, kind } of parts)
    if (asks && !(work.failed ?? []).includes(remedy))
      news.push({
        key: `ask ${remedy}`,
        title: 'A driver is available',
        text: `For ${name || KINDS[kind]?.[0]}. ${WHERE}`,
      });
  return news.filter(
    ({ key }, at) => !told.includes(key) && news.findIndex((other) => other.key === key) === at,
  );
}
