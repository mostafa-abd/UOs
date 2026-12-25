/**
 * What is known about songs. Their files say it (the bridge reads that in system/src/music.rs), and
 * where a file says nothing, its folders and its name do.
 *
 * A song is { path, name, artist, album, by, genres, year, disc, track, seconds, size, added }.
 */
import { fold } from './searches.js';

const palettes = [
  ['#ffb56b', '#e8486f'],
  ['#6bd0ff', '#2b45c9'],
  ['#8a6bff', '#1c1448'],
  ['#c5ec6b', '#1f8f5a'],
  ['#ffd98a', '#a8572a'],
  ['#ff9ac2', '#7a2f9c'],
  ['#7fe3d0', '#17607a'],
];

export const colorsOf = (name) => {
  let sum = 0;
  for (const letter of name) sum = (sum * 31 + letter.codePointAt(0)) >>> 0;
  return palettes[sum % palettes.length];
};

export const byName = new Intl.Collator('en', { numeric: true, sensitivity: 'base' }).compare;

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

const words = (value) =>
  String(value ?? '')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 300);
const first = (value) => Number.parseInt(value, 10) || 0;

/** `file` is what the bridge says: { path, bytes, created, modified, tags }. */
export function songOf(file, root) {
  const guess = trackOf(file.path, root);
  const tags = file.tags ?? {};
  const artist = words(tags.artist) || guess.artist;
  return {
    path: file.path,
    file: guess.file,
    folder: guess.folder,
    name: words(tags.title) || guess.name,
    artist,
    album: words(tags.album) || guess.album,
    hasAlbum: Boolean(words(tags.album)),
    by: words(tags.album_artist),
    genres: [...new Set(words(tags.genre).split(/\s*[;/]\s*/))].filter(Boolean),
    year: Number(/\d{4}/.exec(tags.date ?? '')?.[0] ?? 0),
    disc: first(tags.disc),
    track: first(tags.track),
    seconds: Number(tags.seconds) || 0,
    size: file.bytes ?? 0,
    added: file.created ?? file.modified ?? 0,
    isRead: Boolean(file.tags),
  };
}

const manySongs = (count) => (count === 1 ? '1 song' : `${count} songs`);

const inAlbum = (a, b) => a.disc - b.disc || a.track - b.track || byName(a.file, b.file);

function groups(songs, keysOf, make) {
  const all = new Map();
  for (const song of songs)
    for (const [id, name] of keysOf(song)) {
      if (!all.has(id)) all.set(id, { ...make(song, name), id, name, tracks: [] });
      all.get(id).tracks.push(song);
    }
  return [...all.values()].sort((a, b) => byName(a.name, b.name));
}

/**
 * Albums by name, each with its songs in their order. An album of several artists stays one when
 * its files are in one folder or name the same artist of the album.
 */
export function albumsOf(songs) {
  const keyOf = ({ hasAlbum, album, by, folder }) =>
    hasAlbum ? `${fold(album)}/${by ? fold(by) : folder}` : folder;
  const albums = groups(
    songs,
    (song) => [[keyOf(song), song.album]],
    ({ album }) => ({ colors: colorsOf(album) }),
  );
  for (const album of albums) {
    album.tracks.sort(inAlbum);
    const by = album.tracks.find((track) => track.by)?.by;
    const artists = new Map(
      album.tracks.filter(({ artist }) => artist).map(({ artist }) => [fold(artist), artist]),
    );
    album.artist =
      by ||
      (artists.size > 1
        ? 'Several artists'
        : ([...artists.values()][0] ?? manySongs(album.tracks.length)));
  }
  return albums;
}

const like = (a, b) => byName(a.album, b.album) || inAlbum(a, b);

/** Songs by artist or by genre. Those without one are in the last group. */
export function shelvesOf(songs, kind) {
  const namesOf = kind === 'artist' ? ({ artist }) => [artist] : ({ genres }) => genres;
  const none = kind === 'artist' ? 'Unknown artist' : 'Without a genre';
  const all = groups(
    songs,
    (song) => {
      const names = namesOf(song).filter(Boolean);
      return names.length ? names.map((name) => [fold(name), name]) : [['', none]];
    },
    (_, name) => ({ colors: colorsOf(name) }),
  );
  for (const one of all) one.tracks.sort(like);
  return [...all.filter(({ id }) => id), ...all.filter(({ id }) => !id)];
}

const sorts = {
  name: (a, b) => byName(a.name, b.name),
  artist: (a, b) => byName(a.artist, b.artist) || like(a, b),
  album: (a, b) => like(a, b),
  seconds: (a, b) => a.seconds - b.seconds,
  added: (a, b) => b.added - a.added,
};
export const sorted = (songs, by, isBack = false) => {
  const list = [...songs].sort(sorts[by] ?? sorts.name);
  return isBack ? list.reverse() : list;
};

/** Songs that have all the words in their name, artist, album or genre. */
export function findSongs(songs, text) {
  const wanted = fold(text).split(/\s+/).filter(Boolean);
  if (!wanted.length) return songs;
  return songs.filter(({ name, artist, album, genres }) => {
    const all = fold(`${name} ${artist} ${album} ${genres.join(' ')}`);
    return wanted.every((word) => all.includes(word));
  });
}

export const clockTime = (seconds) => {
  if (!Number.isFinite(seconds)) return '0:00';
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
};

/** "12 songs, 48 minutes", or without the time while it is not known. */
export function sumOf(songs) {
  const minutes = Math.round(songs.reduce((sum, { seconds }) => sum + seconds, 0) / 60);
  const count = manySongs(songs.length);
  if (!minutes || songs.some(({ seconds }) => !seconds)) return count;
  if (minutes < 60) return `${count}, ${minutes} min`;
  return `${count}, ${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}
