/** Turns music files into albums. The folders and names say what is what. */

const palettes = [
  ['#ffb56b', '#e8486f'],
  ['#6bd0ff', '#2b45c9'],
  ['#8a6bff', '#1c1448'],
  ['#c5ec6b', '#1f8f5a'],
  ['#ffd98a', '#a8572a'],
  ['#ff9ac2', '#7a2f9c'],
  ['#7fe3d0', '#17607a'],
];

const colorsOf = (name) => {
  let sum = 0;
  for (const letter of name) sum = (sum * 31 + letter.codePointAt(0)) >>> 0;
  return palettes[sum % palettes.length];
};

const byName = new Intl.Collator('en', { numeric: true, sensitivity: 'base' }).compare;

/** "Artist/Album/02 - Song.mp3" is the song "Song" of that album, and "A - B.mp3" is B by A. */
export function trackOf(path, root = 'Music') {
  const inside = path.startsWith(`${root}/`) ? path.slice(root.length + 1) : path;
  const folders = inside.split('/');
  const file = folders.pop().replace(/\.[^.]+$/, '');
  const plain = file.replace(/^\d{1,3}(?:\s*[-.)_]\s*|\s+)(?=\D)/, '');
  const [, before, after] = plain.match(/^(.+?)\s+[-–]\s+(.+)$/) ?? [];
  return {
    path,
    name: after ?? plain,
    file,
    album: folders.at(-1) ?? 'Single songs',
    artist: before ?? folders.at(-2) ?? '',
    folder: folders.join('/') || './',
  };
}

/** Albums by name, each with its songs in the order of their file names. */
export function albumsOf(paths, root) {
  const albums = new Map();
  for (const track of paths.map((path) => trackOf(path, root))) {
    if (!albums.has(track.folder))
      albums.set(track.folder, {
        id: track.folder,
        name: track.album,
        colors: colorsOf(track.album),
        tracks: [],
      });
    albums.get(track.folder).tracks.push(track);
  }
  for (const album of albums.values()) {
    album.tracks.sort((a, b) => byName(a.file, b.file));
    const artists = new Set(album.tracks.map(({ artist }) => artist).filter(Boolean));
    album.artist =
      artists.size > 1
        ? 'Several artists'
        : ([...artists][0] ?? `${album.tracks.length} song${album.tracks.length === 1 ? '' : 's'}`);
  }
  return [...albums.values()].sort((a, b) => byName(a.name, b.name));
}

export const clockTime = (seconds) => {
  if (!Number.isFinite(seconds)) return '0:00';
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
};
