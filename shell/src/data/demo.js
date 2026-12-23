/** Fictional content for the demo apps. No real people, places or data. */
export const forecast = {
  city: 'Demo City',
  now: 22,
  condition: 'Partly Sunny',
  high: 25,
  low: 14,
  hours: [
    ['Now', 'cloudSun', 22],
    ['1 PM', 'sun', 23],
    ['2 PM', 'sun', 25],
    ['3 PM', 'cloudSun', 24],
    ['4 PM', 'cloud', 22],
    ['5 PM', 'rain', 20],
  ],
  days: [
    ['cloudSun', 14, 25],
    ['sun', 15, 27],
    ['sun', 16, 28],
    ['cloud', 15, 23],
    ['rain', 12, 19],
    ['cloudSun', 13, 22],
    ['sun', 14, 25],
  ],
};

export const conversations = [
  {
    id: 'design',
    name: 'Design Team',
    initials: 'DT',
    hue: 280,
    time: '9:41 AM',
    messages: [
      ['in', 'The new sidebar looks great'],
      ['out', 'Thanks! The glass slider is next'],
      ['in', 'Can we test it on the old laptop?'],
    ],
  },
  {
    id: 'sam',
    name: 'Sam Rivers',
    initials: 'SR',
    hue: 150,
    time: 'Yesterday',
    messages: [
      ['in', 'Did the build finish?'],
      ['out', 'Yes, all checks passed'],
    ],
  },
  {
    id: 'noor',
    name: 'Noor Adel',
    initials: 'NA',
    hue: 25,
    time: 'Monday',
    messages: [
      ['out', 'Lunch at one?'],
      ['in', 'See you there'],
    ],
  },
];

export const mails = [
  {
    id: 'welcome',
    from: 'Universal OS',
    initials: 'UO',
    hue: 205,
    time: '9:30 AM',
    subject: 'Welcome to the prototype',
    body: 'Thank you for trying the shell.\n\nEverything you see here is a demo. Mail accounts are not connected, and nothing you type leaves this page.',
  },
  {
    id: 'memory',
    from: 'Test Lab',
    initials: 'TL',
    hue: 120,
    time: '8:12 AM',
    subject: 'Memory plan for old computers',
    body: 'The first bootable image will be measured on a computer with 2 GB of memory.\n\nUntil then, every number in the project is a target and not a result.',
  },
  {
    id: 'contribute',
    from: 'Community',
    initials: 'CO',
    hue: 330,
    time: 'Yesterday',
    subject: 'How to help',
    body: 'Read CONTRIBUTING.md in the repository to get started.\n\nBug reports from old hardware are especially useful.',
  },
];

export const albums = [
  {
    id: 'first-light',
    name: 'First Light',
    artist: 'Demo Ensemble',
    colors: ['#ffb56b', '#e8486f'],
  },
  { id: 'low-power', name: 'Low Power', artist: 'The Kernels', colors: ['#6bd0ff', '#2b45c9'] },
  {
    id: 'night-build',
    name: 'Night Build',
    artist: 'Compile Crew',
    colors: ['#8a6bff', '#1c1448'],
  },
  {
    id: 'green-fields',
    name: 'Green Fields',
    artist: 'Demo Ensemble',
    colors: ['#c5ec6b', '#1f8f5a'],
  },
  { id: 'warm-boot', name: 'Warm Boot', artist: 'The Kernels', colors: ['#ffd98a', '#a8572a'] },
  {
    id: 'open-source',
    name: 'Open Source',
    artist: 'Various Artists',
    colors: ['#f7f7f9', '#8b93a5'],
  },
];

export const calendarEvents = [
  { id: -1, date: '2026-01-05', start: 600, end: 660, title: 'Planning', calendar: 'Home' },
  { id: -2, date: '2026-01-06', start: 780, end: 900, title: 'Shell review', calendar: 'Work' },
  { id: -3, date: '2026-01-08', start: 660, end: 750, title: 'Hardware test', calendar: 'Family' },
].map((event) => ({ ...event, repeat: 'weekly' }));
