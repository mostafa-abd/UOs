import { prefs } from '../core/prefs.js';

/**
 * Sample Store catalog. Ratings are placeholders until each app has been tested
 * on real hardware. `memory` is the smallest computer, in GB, the app suits.
 */
export const catalog = [
  {
    id: 'vlc',
    name: 'VLC',
    about: 'Video and music player',
    source: 'linux',
    glyph: 'play',
    color: '#ee7a1a',
    memory: 2,
  },
  {
    id: 'office',
    name: 'LibreOffice',
    about: 'Documents, sheets and slides',
    source: 'linux',
    glyph: 'doc',
    color: '#1c7fd6',
    memory: 2,
  },
  {
    id: 'npp',
    name: 'Notepad++',
    about: 'Lightweight text editor',
    source: 'windows',
    glyph: 'pen',
    color: '#3fa34a',
    memory: 2,
  },
  {
    id: '7z',
    name: '7-Zip',
    about: 'Compress and extract files',
    source: 'windows',
    glyph: 'zip',
    color: '#c48a1c',
    memory: 2,
  },
  {
    id: 'wa',
    name: 'WhatsApp Web',
    about: 'Chats from the web version',
    source: 'web',
    glyph: 'messages',
    color: '#1fae5b',
    memory: 2,
  },
  {
    id: 'photopea',
    name: 'Photopea',
    about: 'Photo editing in the browser',
    source: 'web',
    glyph: 'brush',
    color: '#159a8c',
    memory: 4,
  },
  {
    id: 'gimp',
    name: 'GIMP',
    about: 'Photo editing',
    source: 'linux',
    glyph: 'brush',
    color: '#8a6b45',
    memory: 4,
  },
  {
    id: 'code',
    name: 'VS Code',
    about: 'Code editor',
    source: 'linux',
    glyph: 'code',
    color: '#1b7bd0',
    memory: 4,
  },
  {
    id: 'tg',
    name: 'Telegram',
    about: 'Chats from the Android version',
    source: 'android',
    glyph: 'messages',
    color: '#2b9fe0',
    memory: 4,
    limits: 'first launch is slower',
  },
  {
    id: 'krita',
    name: 'Krita',
    about: 'Digital painting',
    source: 'linux',
    glyph: 'brush',
    color: '#cf3f8c',
    memory: 8,
  },
  {
    id: 'kden',
    name: 'Kdenlive',
    about: 'Video editing',
    source: 'linux',
    glyph: 'film',
    color: '#4a62b8',
    memory: 8,
  },
  {
    id: 'steam',
    name: 'Steam',
    about: 'Linux and Windows games',
    source: 'linux',
    glyph: 'game',
    color: '#24344f',
    memory: 8,
    limits: 'some anti-cheat games will not run',
  },
  {
    id: 'blender',
    name: 'Blender',
    about: '3D design',
    source: 'linux',
    glyph: 'cube',
    color: '#e97b1e',
    memory: 16,
  },
  {
    id: 'ps',
    name: 'Photoshop',
    about: 'Photo editing from Adobe',
    source: 'windows',
    glyph: 'brush',
    color: '#154f86',
    memory: 8,
    unsupported: 'recent versions are unreliable',
    alternative: 'photopea',
  },
  {
    id: 'val',
    name: 'Valorant',
    about: 'Online shooter',
    source: 'windows',
    glyph: 'game',
    color: '#cf3340',
    memory: 8,
    unsupported: 'its anti-cheat blocks Linux',
    alternative: 'steam',
  },
  {
    id: 'bank',
    name: 'Banking apps',
    about: 'Android banking apps',
    source: 'android',
    glyph: 'bank',
    color: '#23705a',
    memory: 4,
    unsupported: 'most reject uncertified devices',
  },
  {
    id: 'fcp',
    name: 'Final Cut Pro',
    about: 'Video editing for Mac',
    source: 'apple',
    glyph: 'film',
    color: '#6b3a8f',
    memory: 8,
    unsupported: 'runs on Apple devices only',
    alternative: 'kden',
  },
];

export const sources = {
  linux: 'Linux',
  windows: 'Windows',
  android: 'Android',
  web: 'Web',
  apple: 'Apple',
};

export const memoryOptions = [2, 4, 8, 16];

export const deviceNames = {
  2: 'Old computer, no graphics card',
  4: 'Mid-range computer',
  8: 'Modern computer with a graphics card',
  16: 'Powerful computer with a graphics card',
};

/** What each usage mode adds on top of the same light base. */
export const modes = {
  essential: { name: 'Essential', about: 'Browsing, writing and video.', memory: 2, apps: [] },
  developer: {
    name: 'Developer',
    about: 'Code editor, terminal and tools.',
    memory: 8,
    apps: ['code'],
  },
  gamer: { name: 'Gamer', about: 'Steam and newer graphics drivers.', memory: 8, apps: ['steam'] },
  creative: {
    name: 'Creative',
    about: 'Painting, video and 3D.',
    memory: 16,
    apps: ['gimp', 'krita', 'kden', 'blender'],
  },
};

export const findApp = (id) => catalog.find((app) => app.id === id);

/** Tells the user how an app will behave on this computer before they install it. */
export function rate(app, memory = prefs.memory) {
  if (app.unsupported) return { level: 'no', label: 'Not supported', reason: app.unsupported };
  if (memory < app.memory) {
    return { level: 'no', label: 'Not for this computer', reason: `needs ${app.memory} GB` };
  }
  if (app.limits) return { level: 'limited', label: 'Works with limits', reason: app.limits };
  return { level: 'ok', label: 'Works great', reason: '' };
}
