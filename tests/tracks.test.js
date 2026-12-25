import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  albumsOf,
  clockTime,
  findSongs,
  shelvesOf,
  songOf,
  sorted,
  sumOf,
  trackOf,
} from '../shell/src/data/tracks.js';

const file = (path, tags) => songOf({ path, bytes: 10, created: 5, tags });
const names = (list) => list.map(({ name }) => name);

test('folders and names tell the album, the artist and the song', () => {
  const song = trackOf('Music/Umm Kulthum/Live/02 - Alf Leila.mp3');
  assert.deepEqual([song.name, song.album, song.artist], ['Alf Leila', 'Live', 'Umm Kulthum']);
  assert.equal(trackOf('Music/Fairuz - Nassam.ogg').artist, 'Fairuz');
  assert.equal(trackOf('Music/1999.mp3').name, '1999');
  assert.equal(trackOf('Downloads/song.mp3').album, 'Downloads');
});

test('what a file says about itself comes before its name', () => {
  const song = file('Music/x/01 track.mp3', {
    ...{
      title: ' Alf  Leila\u0000',
      artist: 'Umm Kulthum',
      album: 'Live',
      genre: 'Tarab; Classical',
    },
    ...{ date: '1969-02-06', track: '2/9', disc: '1/2', seconds: 2500.4 },
  });
  assert.deepEqual(
    [song.name.slice(0, 9), song.artist, song.album],
    ['Alf Leila', 'Umm Kulthum', 'Live'],
  );
  assert.deepEqual(song.genres, ['Tarab', 'Classical']);
  assert.deepEqual([song.year, song.track, song.disc, song.isRead], [1969, 2, 1, true]);
  const plain = file('Music/Fairuz - Nassam.ogg', {});
  assert.deepEqual([plain.name, plain.artist, plain.isRead], ['Nassam', 'Fairuz', true]);
  assert.equal(file('Music/a.mp3').isRead, false);
});

test('songs are in order inside their albums', () => {
  const albums = albumsOf(
    ['Music/B/10 z.mp3', 'Music/B/2 a.mp3', 'Music/alone.mp3'].map((p) => file(p)),
  );
  assert.deepEqual(names(albums), ['B', 'Single songs']);
  assert.deepEqual(names(albums[0].tracks), ['a', 'z']);
  assert.equal(albums[0].artist, '2 songs');
  assert.ok(albums.every(({ id }) => id));
  assert.equal(clockTime(125.4), '2:05');
  assert.equal(clockTime(Number.NaN), '0:00');
});

test('an album is one, also with several artists or in several folders', () => {
  const hits = [
    file('Music/Hits/1.mp3', { title: 'One', album: 'Hits', artist: 'A', track: '2' }),
    file('Music/Hits/2.mp3', { title: 'Two', album: 'Hits', artist: 'B', track: '1' }),
    file('Music/Other/1.mp3', { title: 'Three', album: 'Hits', artist: 'C' }),
    file('Music/Set/CD1/1.mp3', { title: 'x', album: 'Set', album_artist: 'D', disc: '2' }),
    file('Music/Set/CD2/1.mp3', { title: 'y', album: 'set', album_artist: 'd', disc: '1' }),
  ];
  const albums = albumsOf(hits);
  assert.deepEqual(names(albums), ['Hits', 'Hits', 'Set']);
  assert.deepEqual(names(albums[0].tracks), ['Two', 'One']);
  assert.equal(albums[0].artist, 'Several artists');
  assert.deepEqual([albums[2].artist, ...names(albums[2].tracks)], ['d', 'y', 'x']);
});

test('shelves, order and search', () => {
  const songs = [
    file('Music/a.mp3', { title: 'أغنية', artist: 'فيروز', genre: 'Pop/Folk', seconds: 60 }),
    file('Music/b.mp3', { title: 'Café', artist: 'Fairuz', seconds: 3600 }),
    file('Music/c.mp3', { title: 'Bus 2', artist: 'fairuz', seconds: 30 }),
  ];
  assert.deepEqual(names(shelvesOf(songs, 'artist')), ['Fairuz', 'فيروز']);
  const genres = shelvesOf(songs, 'genre');
  assert.deepEqual(names(genres), ['Folk', 'Pop', 'Without a genre']);
  assert.equal(genres.at(-1).tracks.length, 2);
  assert.deepEqual(names(findSongs(songs, 'cafe FAIR')), ['Café']);
  assert.equal(
    findSongs(songs, 'اغنيه').length,
    1,
    'letters that are written in more than one way',
  );
  assert.deepEqual(names(sorted(songs, 'seconds')), ['Bus 2', 'أغنية', 'Café']);
  assert.deepEqual(names(sorted(songs, 'seconds', true)), ['Café', 'أغنية', 'Bus 2']);
  assert.equal(sumOf(songs), '3 songs, 1 h 2 min');
  assert.equal(sumOf([file('Music/a.mp3')]), '1 song');
});
