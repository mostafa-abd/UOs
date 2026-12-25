import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import {
  canStart,
  clock,
  compareSum,
  contentText,
  exactSize,
  kindsText,
  levelOf,
  mediaRows,
  modeOf,
} from '../shell/src/data/facts.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

test('sizes and counts are said in words', () => {
  assert.equal(exactSize(320), '320 bytes');
  assert.equal(exactSize(4_200_000), '4.2 MB (4,200,000 bytes)');
  assert.equal(contentText({ files: 1, folders: 1 }, 1), '1 file');
  assert.equal(contentText({ files: 1200, folders: 13 }, 1), '1,200 files, 12 folders');
  const kinds = ['picture', 'folder', 'picture', 'file', 'text'].map((kind) => ({ kind }));
  assert.equal(kindsText(kinds), '2 pictures, 2 files, 1 folder');
  assert.deepEqual([clock(61.5), clock(3725), clock(0)], ['1:02', '1:02:05', '0:00']);
});

test('only what a file says about itself gets a row', () => {
  assert.deepEqual(mediaRows({}), []);
  const song = { seconds: 215.3, bitrate: 192000, sound: 'mp3', channels: 2, samples: 44100 };
  assert.deepEqual(mediaRows({ ...song, title: 'Morning' }), [
    ['Title', 'Morning'],
    ['Length', '3:35'],
    ['Sound', 'MP3 · stereo · 44.1 kHz'],
    ['Bit rate', '192 kbit/s'],
  ]);
  const picture = Object.fromEntries(
    mediaRows({
      ...{ width: 4032, height: 3024, maker: 'NIKON CORPORATION', model: 'NIKON Z 6' },
      ...{ taken: '2026:08:15 14:03:20', exposure: 0.005, aperture: 2.8, iso: 400, focal: 35 },
      ...{ latitude: -30.5, longitude: 0 },
    }),
  );
  assert.equal(picture.Dimensions, '4,032 × 3,024 pixels');
  assert.equal(picture.Camera, 'NIKON Z 6');
  assert.equal(picture.Exposure, '1/200 s · f/2.8 · ISO 400 · 35 mm');
  assert.equal(picture.Place, '30.50000° S, 0.00000° E');
  assert.match(picture.Taken, /August 15, 2026/);
  assert.equal(mediaRows({ taken: 'yesterday' }).length, 0);
});

test('rights go from digits to words and back', () => {
  const read = (mode, folder) => ({
    ...{ owner: levelOf(mode, 2), group: levelOf(mode, 1), others: levelOf(mode, 0) },
    ...{ start: canStart(mode), folder },
  });
  assert.deepEqual(read(0o640, false), {
    ...{ owner: 'change', group: 'look', others: 'none' },
    ...{ start: false, folder: false },
  });
  for (const [mode, folder] of [
    [0o644, false],
    [0o755, false],
    [0o600, false],
    [0o750, true],
    [0o555, true],
  ])
    assert.equal(modeOf(read(mode, folder)), mode.toString(8));
});

test('a checksum is compared however it was written', () => {
  const sums = {
    md5: 'd41d8cd98f00b204e9800998ecf8427e',
    sha1: 'da39a3ee5e6b4b0d3255bfef95601890afd80709',
  };
  assert.equal(compareSum('D41D8CD9 8F00B204 E9800998 ECF8427E', sums), true);
  assert.equal(compareSum('a'.repeat(40), sums), false);
  for (const text of ['', 'abc', 'not a checksum, but quite a long text'])
    assert.equal(compareSum(text, sums), null);
});
