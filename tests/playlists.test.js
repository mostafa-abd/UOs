import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  followMarks,
  followSongs,
  goodRules,
  isHeard,
  movedMarks,
  movedSongs,
  moveRows,
  readList,
  smartSongs,
  withHeart,
  withList,
  withPlay,
  withoutRows,
  withSongs,
  writeList,
} from '../shell/src/data/playlists.js';
import { songOf } from '../shell/src/data/tracks.js';

const DAY = 86_400_000;
const NOW = 1_800_000_000_000;
const song = (path, name, more = {}) => {
  const { size = 100, added = NOW, ...tags } = more;
  return songOf({
    path,
    bytes: size,
    created: added,
    tags: { title: name, seconds: 200, ...tags },
  });
};
const names = (list) => list.map(({ name }) => name).join(' ');

test('songs go into a list, to another place in it, and out again', () => {
  const [a, b, c] = ['a', 'b', 'c'].map((name) => song(`Music/${name}.mp3`, name));
  let lists = withList(withList([], ' My  list '), 'Other');
  assert.deepEqual(
    lists.map(({ id, name }) => [id, name]),
    [
      [1, 'My list'],
      [2, 'Other'],
    ],
  );
  lists = withSongs(lists, 1, [a, b]);
  lists = withSongs(lists, '1', [c, a], 1);
  assert.equal(names(lists[0].songs), 'a c a b');
  assert.deepEqual(lists[1].songs, []);
  assert.equal(names(withoutRows(lists, 1, [0, 3])[0].songs), 'c a');
  assert.equal(names(moveRows(lists[0].songs, [0, 1], 4)), 'a b a c');
  assert.equal(names(moveRows(lists[0].songs, [3], 0)), 'b a c a');
  assert.equal(names(moveRows(lists[0].songs, [1, 2], 2)), 'a c a b', 'onto themselves');
  const smart = withList(lists, 'Smart', { rules: [] });
  assert.equal(smart.at(-1).songs, undefined);
  assert.deepEqual(withSongs(smart, 3, [a]).at(-1), smart.at(-1), 'only rules fill it');
});

test('songs that moved are found again', () => {
  const old = song('Music/Old/one.mp3', 'One', { artist: 'A', size: 11 });
  const other = song('Music/Old/two.mp3', 'Two', { artist: 'A', size: 22 });
  const twin = song('Music/Old/three.mp3', 'Three', { artist: 'A', size: 33 });
  const far = song('Downloads/four.mp3', 'Four', { size: 44 });
  const lists = withSongs(withList([], 'L'), 1, [old, other, twin, far]);
  const now = [
    song('Music/New/one.mp3', 'Another title', { size: 11 }),
    // Another name and other tags in the file, but the same song.
    song('Music/New/02 two.mp3', 'Two', { artist: 'a', size: 23, seconds: 201 }),
    song('Music/x.mp3', 'Three', { artist: 'A', size: 1 }),
    song('Music/y.mp3', 'Three', { artist: 'A', size: 2 }),
    song('Music/four.mp3', 'Four', { size: 44 }),
  ];
  const [{ songs }] = followSongs(lists, now);
  assert.deepEqual(
    songs.map(({ path }) => path),
    ['Music/New/one.mp3', 'Music/New/02 two.mp3', 'Music/Old/three.mp3', 'Downloads/four.mp3'],
    'nothing is guessed when two songs fit, and files elsewhere may be on another disk',
  );
  assert.equal(followSongs(lists, []), lists, 'an empty folder takes nothing away');
  assert.equal(followSongs(lists, [old, other, twin]), lists);
  const marks = withPlay(withHeart({}, [old], true), old, NOW);
  const followed = followMarks(marks, now);
  assert.deepEqual(Object.keys(followed), ['Music/New/one.mp3']);
  assert.deepEqual(
    [followed['Music/New/one.mp3'].heart, followed['Music/New/one.mp3'].count],
    [true, 1],
  );
});

test('a move in Files is followed at once', () => {
  const lists = withSongs(withList([], 'L'), 1, [
    song('Music/A/a.mp3', 'a'),
    song('Music/AB/b.mp3', 'b'),
  ]);
  const [{ songs }] = movedSongs(lists, 'Music/A', 'Music/C');
  assert.deepEqual(
    songs.map(({ path }) => path),
    ['Music/C/a.mp3', 'Music/AB/b.mp3'],
  );
  assert.equal(movedSongs(lists, 'Music/Z', 'Music/C'), lists);
  assert.deepEqual(movedMarks({ 'Music/A/a.mp3': { count: 1 } }, 'Music/A/a.mp3', 'b.mp3'), {
    'b.mp3': { count: 1 },
  });
});

test('hearts and plays are only kept where there are some', () => {
  const one = song('Music/a.mp3', 'a');
  const loved = withHeart({}, [one], true);
  assert.deepEqual(withHeart(loved, [one], false), {});
  const played = withPlay(withPlay(loved, one, 5), one, 9);
  assert.deepEqual([played[one.path].count, played[one.path].last], [2, 9]);
  assert.equal(withHeart(played, [one], false)[one.path].count, 2);
  assert.ok(isHeard(100, 200) && isHeard(241, 4000) && !isHeard(99, 200) && !isHeard(4, 6));
});

test('smart lists follow their rules', () => {
  const songs = [
    song('Music/a.mp3', 'a', {
      artist: 'Fairuz',
      genre: 'Folk',
      date: '1970',
      added: NOW - 3 * DAY,
    }),
    song('Music/b.mp3', 'b', {
      artist: 'Fairuz',
      genre: 'Jazz',
      date: '1999',
      added: NOW - 50 * DAY,
    }),
    song('Music/c.mp3', 'c', {
      artist: 'Other',
      genre: 'folk',
      seconds: 700,
      added: NOW - 90 * DAY,
    }),
  ];
  const marks = {
    'Music/a.mp3': { count: 4, last: NOW - 40 * DAY },
    'Music/c.mp3': { heart: true, count: 9, last: NOW - DAY },
  };
  const found = (rules, more = {}) => names(smartSongs({ rules, ...more }, songs, marks, NOW));
  assert.equal(found([{ field: 'artist', how: 'is', value: 'fairuz' }]), 'a b');
  assert.equal(found([{ field: 'genre', how: 'has', value: 'FOL' }]), 'a c');
  assert.equal(found([{ field: 'genre', how: 'not', value: 'folk' }]), 'b');
  assert.equal(
    found([{ field: 'year', how: 'from', value: 1980 }]),
    'b',
    'without a year it does not fit',
  );
  assert.equal(found([{ field: 'year', how: 'until', value: 1980 }]), 'a');
  assert.equal(found([{ field: 'added', how: 'within', value: 60 }]), 'a b');
  assert.equal(found([{ field: 'last', how: 'before', value: 30 }]), 'a b');
  assert.equal(found([{ field: 'count', how: 'never' }]), 'b');
  assert.equal(found([{ field: 'count', how: 'least', value: 4 }], { sort: 'count' }), 'c a');
  assert.equal(found([{ field: 'heart', how: 'yes' }]), 'c');
  assert.equal(found([{ field: 'length', how: 'over', value: 5 }]), 'c');
  const two = [
    { field: 'heart', how: 'yes' },
    { field: 'year', how: 'is', value: 1970 },
  ];
  assert.equal(found(two), '');
  assert.equal(found(two, { every: false }), 'a c');
  assert.equal(found([{ field: 'length', how: 'over', value: 0 }], { most: 2 }), 'a b');
  assert.equal(found([]), '', 'without a rule nothing fits');
});

test('rules from a form or a file are checked', () => {
  assert.deepEqual(
    goodRules([
      { field: 'artist', how: 'has', value: ' ' },
      { field: 'constructor', how: 'is', value: 1 },
      { field: 'year', how: 'nonsense', value: '1990' },
      { field: 'heart', how: 'no', value: '' },
      { field: 'count', how: 'never', value: '' },
    ]),
    [
      { field: 'year', how: 'is', value: 1990 },
      { field: 'heart', how: 'no', value: 0 },
      { field: 'count', how: 'never', value: 0 },
    ],
  );
});

test('files with lists are read and written', () => {
  const text =
    '\uFEFF#EXTM3U\r\n#PLAYLIST:Road\r\n#EXTINF:123,Fairuz - Nassam\r\n..\\Fairuz\\Nassam.mp3\r\n\r\n#EXTINF:-1,Radio\r\nhttps://example.org/live\r\n#EXTVLCOPT:x\r\nfile:///home/me/a.mp3\r\nplain, name.ogg';
  const { name, songs, left } = readList(text);
  assert.deepEqual([name, left, songs.length], ['Road', 1, 3]);
  assert.deepEqual(songs[0], {
    route: '..\\Fairuz\\Nassam.mp3',
    name: 'Nassam',
    artist: 'Fairuz',
    seconds: 123,
  });
  assert.deepEqual([songs[1].route, songs[1].name], ['file:///home/me/a.mp3', '']);
  const rows = [
    { route: '#1 hit.mp3', name: 'Hit', artist: 'A', seconds: 61.4 },
    { route: '../b.mp3', name: 'B\nC', artist: '', seconds: 0 },
  ];
  const again = readList(writeList('Two\nlines', rows));
  assert.equal(again.name, 'Two lines');
  assert.deepEqual(
    again.songs.map(({ route }) => route),
    ['./#1 hit.mp3', '../b.mp3'],
  );
  assert.deepEqual([again.songs[0].seconds, again.songs[1].name], [61, 'B C']);
});
