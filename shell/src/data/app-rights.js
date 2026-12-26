/** What an app may do on this computer, from the rights of its Flatpak, in words for everybody. */

const LINE = {
  network: ['web', 'Uses the internet'],
  files: ['home', 'Reads and changes all your files'],
  readFiles: ['home', 'Reads all your files'],
  documents: ['documents', 'Reads and changes your Documents'],
  downloads: ['downloads', 'Reads and changes your Downloads'],
  media: ['pictures', 'Reads your pictures, music or videos'],
  folders: ['home', 'Reads some of your other folders'],
  devices: ['laptop', 'Uses connected devices, such as cameras and game controllers'],
  sound: ['volume', 'Plays sound and can use the microphone'],
  screen: [
    'laptop',
    'Uses an older display method, in which it can detect the keys you press in some other apps',
  ],
  free: ['info', 'Can start programs outside its sandbox, so it can do everything that you can'],
  nothing: ['lock', 'Cannot access your files. It only receives what you open in it'],
};

const HOME = /^(home|~|host|host:create|home:create|host:rw|home:rw)$/;
const MEDIA = /^xdg-(pictures|music|videos)/;

/** The kinds of rights in the list that Flathub has for an app. */
export function rightsOf({ shared = [], sockets = [], devices = [], filesystems = [], ...rest }) {
  const rights = new Set();
  const has = (test) => filesystems.some((place) => test.test(place));
  if (shared.includes('network')) rights.add('network');
  if (has(HOME)) rights.add('files');
  else {
    if (has(/^(home|~|host):ro$/)) rights.add('readFiles');
    if (has(/^xdg-documents/)) rights.add('documents');
    if (has(/^xdg-download/)) rights.add('downloads');
    if (has(MEDIA)) rights.add('media');
    if (has(/^(~?\/|xdg-(desktop|public-share|templates))/)) rights.add('folders');
    if (!['readFiles', 'documents', 'downloads', 'media', 'folders'].some((id) => rights.has(id)))
      rights.add('nothing');
  }
  if (devices.includes('all')) rights.add('devices');
  if (sockets.includes('pulseaudio')) rights.add('sound');
  if (sockets.includes('x11') && !sockets.includes('fallback-x11')) rights.add('screen');
  if ((rest['session-bus']?.talk ?? []).includes('org.freedesktop.Flatpak')) rights.add('free');
  return [...rights];
}

/** The words of the catalogue of the uos Store for the same things. */
const words = {
  network: 'network',
  home: 'files',
  'all-files': 'files',
  documents: 'documents',
  downloads: 'downloads',
  devices: 'devices',
  camera: 'devices',
  microphone: 'sound',
  sound: 'sound',
  x11: 'screen',
  commands: 'free',
};
export function rightsOfWords(list) {
  const rights = [...new Set(list.map((word) => words[word]).filter(Boolean))];
  const seesFiles = ['files', 'documents', 'downloads'].some((id) => rights.includes(id));
  return seesFiles ? rights : [...rights, 'nothing'];
}

/** The most important first: { icon, text, strong }. */
const order = [
  'free',
  'files',
  'readFiles',
  'documents',
  'downloads',
  'media',
  'folders',
  'nothing',
];
export const describeRights = (rights) =>
  [...rights]
    .sort((a, b) => (order.indexOf(a) + 1 || 99) - (order.indexOf(b) + 1 || 99))
    .map((id) => ({
      icon: LINE[id][0],
      text: LINE[id][1],
      strong: ['free', 'files'].includes(id),
    }));
