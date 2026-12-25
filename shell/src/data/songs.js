/**
 * The library of Music: the songs in the Music folder, those of playlists that lie elsewhere, and
 * what the person did with them. The bridge reads what a song says about itself in small steps,
 * and only while somebody looks.
 */
import { prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { sampleSongs } from './demo.js';
import { onFileMove } from './folders.js';
import { onLeft } from './player.js';
import {
  followMarks,
  followSongs,
  isHeard,
  isSmart,
  movedMarks,
  movedSongs,
  smartSongs,
  withHeart,
  withPlay,
} from './playlists.js';
import { byName, songOf } from './tracks.js';

const ROOT = 'Music';
/** The bridge answers after a moment with as many of them as it could read. */
const STEP = 80;

export const library = { songs: [], loaded: false, error: null, left: 0 };
let paths = new Map();
/** Songs of playlists that lie outside the Music folder: path → song, or null when it is gone. */
const others = new Map();
const listeners = [];
export const onSongs = (listener) => listeners.push(listener);
const tell = () => listeners.forEach((listener) => listener());

const ask = async (name, ...args) => {
  if (system) return call(name, ...args);
  if (name === 'songs.all') return sampleSongs;
  return Object.fromEntries(
    args[0].map((path) => [path, sampleSongs.find((song) => song.path === path) ?? null]),
  );
};

function take(songs) {
  library.songs = songs;
  library.left = songs.filter(({ isRead }) => !isRead).length;
  paths = new Map(songs.map((song) => [song.path, song]));
}

/** Songs that moved keep their place in the lists, their heart and how often they were played. */
const keep = (key, value) => value !== prefs[key] && setPref(key, value);
function follow() {
  keep('playlists', followSongs(prefs.playlists, library.songs));
  keep('songMarks', followMarks(prefs.songMarks, library.songs));
}
/** A new name or place that Files gives is known at once. */
onFileMove((from, to) => {
  keep('playlists', movedSongs(prefs.playlists, from, to));
  keep('songMarks', movedMarks(prefs.songMarks, from, to));
});

let mark = '';
let work = null;
async function look() {
  try {
    const files = await ask('songs.all');
    const next = JSON.stringify(files);
    if (library.loaded && next === mark) return;
    mark = next;
    take(files.map((file) => songOf(file)));
    Object.assign(library, { loaded: true, error: null });
    follow();
  } catch (error) {
    Object.assign(library, { loaded: true, error: error.message });
  }
  tell();
}
export const refreshSongs = () => (work ??= look().finally(() => (work = null)));
export const needSongs = () => (library.loaded ? Promise.resolve() : refreshSongs());

/** Songs in these lists that are not in the Music folder. */
const strangers = () => [
  ...new Set(
    prefs.playlists
      .flatMap((list) => list.songs ?? [])
      .map(({ path }) => path)
      .filter((path) => !paths.has(path) && !path.startsWith(`${ROOT}/`)),
  ),
];

/** Asks again for songs on disks, which come and go. */
export const lookElsewhere = () => others.clear();

let isReading = false;
/** Reads on while `isWanted()` says so. The list on the screen fills step by step. */
export async function readSongs(isWanted) {
  if (isReading) return;
  isReading = true;
  try {
    while (isWanted() && library.loaded) {
      const far = strangers().filter((path) => !others.has(path));
      const unread = library.songs.filter(({ isRead }) => !isRead).map(({ path }) => path);
      const next = [...far, ...unread].slice(0, STEP);
      if (!next.length) break;
      const answer = await ask('songs.read', next, far.length + unread.length <= next.length);
      const facts = new Map(
        Object.entries(answer).map(([path, file]) => [path, file && songOf(file)]),
      );
      if (!facts.size) break;
      for (const path of far) if (facts.has(path)) others.set(path, facts.get(path));
      // One that is gone since the folder was read says nothing, and is not asked again.
      take(
        library.songs.map((song) =>
          facts.has(song.path) ? (facts.get(song.path) ?? { ...song, isRead: true }) : song,
        ),
      );
      if (!library.left) follow();
      tell();
    }
  } catch {
    // The names of the files are enough until the next look.
  } finally {
    isReading = false;
  }
}

/** What is known about a song, by its path. */
export const songAt = (path) => paths.get(path) ?? others.get(path) ?? null;

/**
 * The rows of a list by hand: { song, at, isGone }. A song of another disk that was not asked for yet
 * shows what the list remembers.
 */
export const rowsOf = (list) =>
  list.songs.map((entry, at) => {
    const known = songAt(entry.path);
    const isInside = entry.path.startsWith(`${ROOT}/`);
    const isGone = !known && (isInside ? library.loaded : others.has(entry.path));
    return { at, isGone, song: known ?? { album: '', genres: [], by: '', ...entry } };
  });

/** The songs that a list plays now, without those that are gone. */
export const songsOf = (list) =>
  isSmart(list)
    ? smartSongs(list, library.songs, prefs.songMarks)
    : rowsOf(list)
        .filter(({ isGone }) => !isGone)
        .map(({ song }) => song);

export const hasHeart = (path) => Boolean(prefs.songMarks[path]?.heart);
export const setHeart = (songs, heart) =>
  setPref('songMarks', withHeart(prefs.songMarks, songs, heart));

onLeft((path, reached, seconds) => {
  if (!isHeard(reached, seconds)) return;
  const song = songAt(path) ?? { ...songOf({ path }), seconds };
  setPref('songMarks', withPlay(prefs.songMarks, song));
});

/** Files of the user as songs, for a playlist. A folder brings what is in it. */
export async function songsFrom(files, folders = []) {
  const all = [...files];
  for (const folder of system ? folders : [])
    all.push(
      ...(await call('files.collect', folder, 'audio')).map(({ path }) => path).sort(byName),
    );
  const unknown = all.filter((path) => !songAt(path));
  for (let at = 0; at < unknown.length;) {
    const answer = await ask('songs.read', unknown.slice(at, at + STEP), true);
    const names = Object.keys(answer);
    if (!names.length) break;
    for (const name of names) others.set(name, answer[name] && songOf(answer[name]));
    at += names.length;
  }
  return all.map(songAt).filter(Boolean);
}
