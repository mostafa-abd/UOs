import { installed } from '../core/system.js';

/**
 * Built-in apps: name, icon colors and the size of a new window. `words` are what people from other
 * systems may search for.
 */
export const systemApps = {
  files: {
    name: 'Files',
    colors: ['#5fc3ff', '#0a7cf5'],
    size: [800, 490],
    words: 'finder explorer',
  },
  apps: { name: 'Apps', colors: ['#ffffff', '#eceef2'] },
  browser: {
    name: 'Browser',
    colors: ['#ffffff', '#e9ecf2'],
    size: [960, 620],
    words: 'internet web chromium',
  },
  messages: { name: 'Messages', colors: ['#6bea78', '#1cc13f'], size: [860, 560] },
  mail: { name: 'Mail', colors: ['#3fb2ff', '#0a6ff5'], size: [1040, 600] },
  photos: { name: 'Photos', colors: ['#8ad4ff', '#4f78f2'], size: [960, 600] },
  calendar: { name: 'Calendar', colors: ['#ffffff', '#f3f3f5'], size: [1040, 620] },
  reminders: { name: 'Reminders', colors: ['#ffffff', '#f1f1f4'], size: [780, 560] },
  notes: { name: 'Notes', colors: ['#ffffff', '#f1f1f4'], size: [940, 580] },
  office: {
    name: 'Office',
    colors: ['#ffffff', '#e6eaf2'],
    size: [900, 620],
    words: 'microsoft 365 word excel powerpoint documents',
  },
  writer: {
    name: 'Word Processor',
    colors: ['#6fb1ff', '#1a5fe6'],
    size: [560, 420],
    words: 'word docx document letter',
  },
  tables: {
    name: 'Tables',
    colors: ['#63e08d', '#0f9a4c'],
    size: [560, 420],
    words: 'excel xlsx csv spreadsheet sheets numbers',
  },
  slides: {
    name: 'Slides',
    colors: ['#ffb45f', '#ee6410'],
    size: [560, 420],
    words: 'powerpoint pptx presentation keynote',
  },
  pdf: {
    name: 'PDF',
    colors: ['#ff8a7d', '#dc2a26'],
    size: [560, 420],
    words: 'acrobat reader sign form preview',
  },
  editor: {
    name: 'Text Editor',
    colors: ['#ffffff', '#eceef3'],
    size: [760, 560],
    words: 'notepad',
  },
  weather: { name: 'Weather', colors: ['#5ab8f5', '#1c66d2'], size: [940, 620] },
  music: { name: 'Music', colors: ['#ff6379', '#f0203f'], size: [960, 600] },
  store: { name: 'Store', colors: ['#3fb8ff', '#0a6cf0'], size: [1000, 640] },
  calculator: { name: 'Calculator', colors: ['#6a6d75', '#2c2e33'], size: [248, 420] },
  terminal: {
    name: 'Terminal',
    colors: ['#2e2f33', '#0b0c0e'],
    size: [640, 410],
    words: 'command prompt console',
  },
  activity: {
    name: 'Activity',
    colors: ['#3d434e', '#14171d'],
    size: [780, 580],
    words: 'task manager processes monitor',
  },
  cleaner: {
    name: 'Cleaner',
    colors: ['#62e2c9', '#0b97b4'],
    size: [540, 660],
    words: 'performance speed disk space storage memory',
  },
  settings: {
    name: 'System Settings',
    colors: ['#b4b8c0', '#6f737b'],
    size: [740, 690],
    words: 'control panel preferences',
  },
  /** Gone once the system is on a disk. */
  setup: {
    name: 'Install Universal OS',
    colors: ['#5fd0ff', '#0a6cf0'],
    size: [560, 610],
    hidden: installed,
  },
  info: { name: 'Info', colors: ['#aeb1b8', '#74777e'], size: [300, 560], hidden: true },
  about: {
    name: 'About This Computer',
    colors: ['#aeb1b8', '#74777e'],
    size: [290, 450],
    hidden: true,
  },
};

export const dockApps = [
  'files',
  'apps',
  'browser',
  'messages',
  'mail',
  'photos',
  'calendar',
  'reminders',
  'notes',
  'office',
  'weather',
  'music',
  'calculator',
  'store',
  'settings',
];
