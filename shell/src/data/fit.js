/** "Does this computer fit?" The rules and their words are in system/data/fit.json. */

/** What stands behind each part, and how loud it is. */
export const verdicts = {
  works: ['Works', 'good'],
  limits: ['With limits', 'warn'],
  no: ['Not compatible', 'bad'],
};

/** For the prototype. */
export const sampleFit = {
  answer: 'limits',
  title: 'This computer is compatible, with limitations',
  text: 'Universal OS runs on it. The marked components show what to expect.',
  parts: [
    {
      id: 'processor',
      name: 'Processor',
      state: 'works',
      text: '64-bit, and recent enough for all apps.',
    },
    { id: 'start', name: 'Startup', state: 'works', text: 'Secure Boot is on and can stay on.' },
    {
      id: 'memory',
      name: 'Memory',
      state: 'limits',
      text: 'Sufficient for the desktop, the web and office work. Keep only a few apps open. Android will be slow.',
    },
    {
      id: 'disk',
      name: 'Disk',
      state: 'limits',
      text: 'It is a hard disk. Everything works, but starting and opening apps take longer than with an SSD.',
    },
    { id: 'graphics', name: 'Graphics', state: 'works', text: 'Its free driver is included.' },
    { id: 'wifi', name: 'Wi-Fi', state: 'works', text: 'Its driver is included.' },
  ],
  names: { processor: 'Sample Processor', start: 'UEFI', graphics: 'Sample Graphics' },
  facts: { memory: 1890, disk: 500e9 },
};
