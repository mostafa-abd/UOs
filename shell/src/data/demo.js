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

/** Songs for the prototype, as the bridge would list them: album, artist, genre, year and names. */
const sampleAlbums = [
  [
    'First Light',
    'Demo Ensemble',
    'Classical',
    2019,
    'Window Seat',
    'Tea at Six',
    'Slow Bus',
    'Home',
  ],
  [
    'Low Power',
    'The Kernels',
    'Electronic',
    2021,
    'Two Gigabytes',
    'Idle',
    'Fan Noise',
    'Lid Closed',
  ],
  ['Night Build', 'Compile Crew', 'Electronic', 2023, 'Warnings Only', 'Green Bar', 'Ship It'],
  ['Green Fields', 'Demo Ensemble', 'Folk', 2016, 'Gate', 'Rain on Tin', 'Long Road', 'Harvest'],
  ['Warm Boot', 'The Kernels', 'Rock', 2018, 'Post', 'Loader', 'Login', 'Good Morning'],
  ['Open Source', 'Various Artists', 'Rock', 2024, 'Fork', 'Merge', 'Thank You'],
];
const lengthOf = (album, song) => 95 + ((album * 47 + song * 61) % 260);
export const sampleSongs = sampleAlbums.flatMap(([album, artist, genre, year, ...names], a) =>
  names.map((title, i) => ({
    path: `Music/${artist}/${album}/${String(i + 1).padStart(2, '0')} ${title}.mp3`,
    bytes: 3_000_000 + a * 100_000 + i * 1000,
    created: Date.now() - (a * 9 + i) * 86_400_000,
    tags: {
      title,
      artist,
      album,
      genre,
      date: String(year),
      track: String(i + 1),
      seconds: lengthOf(a, i),
    },
  })),
);
export const sampleSeconds = (path) =>
  sampleSongs.find((song) => song.path === path)?.tags.seconds ?? 180;

export const calendarEvents = [
  { id: -1, date: '2026-01-05', start: 600, end: 660, title: 'Planning', calendar: 'Home' },
  { id: -2, date: '2026-01-06', start: 780, end: 900, title: 'Shell review', calendar: 'Work' },
  { id: -3, date: '2026-01-08', start: 660, end: 750, title: 'Hardware test', calendar: 'Family' },
].map((event) => ({ ...event, repeat: 'weekly' }));
