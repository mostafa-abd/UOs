import assert from 'node:assert/strict';
import { test } from 'node:test';
import { albumsOf, clockTime, trackOf } from '../shell/src/data/tracks.js';

test('folders and names tell the album, the artist and the song', () => {
  const song = trackOf('Music/Umm Kulthum/Live/02 - Alf Leila.mp3');
  assert.deepEqual([song.name, song.album, song.artist], ['Alf Leila', 'Live', 'Umm Kulthum']);
  assert.equal(trackOf('Music/Fairuz - Nassam.ogg').artist, 'Fairuz');
  assert.equal(trackOf('Music/1999.mp3').name, '1999');
  assert.equal(trackOf('Downloads/song.mp3').album, 'Downloads');
});

test('songs are in order inside their albums', () => {
  const albums = albumsOf(['Music/B/10 z.mp3', 'Music/B/2 a.mp3', 'Music/alone.mp3']);
  assert.deepEqual(
    albums.map(({ name }) => name),
    ['B', 'Single songs'],
  );
  assert.deepEqual(
    albums[0].tracks.map(({ name }) => name),
    ['a', 'z'],
  );
  assert.equal(albums[0].artist, '2 songs');
  assert.ok(albums.every(({ id }) => id));
  assert.equal(clockTime(125.4), '2:05');
  assert.equal(clockTime(Number.NaN), '0:00');
});
