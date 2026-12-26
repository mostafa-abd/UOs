import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  bigFiles,
  checkText,
  formatName,
  healthLine,
  kinds,
  shares,
  wasted,
} from '../shell/src/data/storage.js';

test('the largest kind comes first, and the system last', () => {
  const rows = shares({ disk: 100, parts: { system: 50, music: 5, videos: 20, trash: 0 } });
  assert.deepEqual(
    rows.map(({ id, part }) => [id, part]),
    [
      ['videos', 20],
      ['music', 5],
      ['system', 50],
    ],
  );
  assert.equal(new Set(kinds.map(([id]) => id)).size, kinds.length);
});

test('old files are the ones that nobody opened for a year', () => {
  const day = 24 * 3600;
  const files = [
    { name: 'new', time: 900 * day },
    { name: 'old', time: 500 * day },
    { name: 'older', time: 400 * day },
  ];
  const names = (way) => bigFiles(files, way, 1000 * day).map(({ name }) => name);
  assert.deepEqual(names('size'), ['new', 'old', 'older']);
  assert.deepEqual(names('old'), ['older', 'old']);
});

test('one copy of each group is not wasted', () => {
  assert.equal(
    wasted([
      { size: 10, files: [1, 2, 3] },
      { size: 5, files: [1, 2] },
    ]),
    25,
  );
});

test('disks are described in plain words', () => {
  assert.equal(formatName('vfat'), 'FAT32');
  assert.equal(formatName(''), 'Empty');
  assert.equal(healthLine(null), '');
  assert.equal(
    healthLine({ state: 'good', used: 4, hours: 12000, warm: 31 }),
    'Healthy · 96% of its expected life is left · on for 12,000 hours · 31 °C',
  );
  assert.match(healthLine({ state: 'bad' }), /^This disk is failing/);
  assert.match(checkText({ state: 'finished', errors: 0, lost: 0, when: 'Mon' }), /found \(Mon\)/);
  assert.match(checkText({ state: 'finished', errors: 2, lost: 0, when: 'Mon' }), /repaired/);
  assert.match(checkText(null), /not been done yet/);
});
