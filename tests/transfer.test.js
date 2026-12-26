import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  findItem,
  folders,
  fullTitleOf,
  newBatch,
  refOf,
  renameItem,
  reverse,
  titleOf,
} from '../shell/src/data/folders.js';
import { prefs } from '../shell/src/core/prefs.js';
import { carrySamples, chooseAll, makeGauge, planSamples } from '../shell/src/data/transfer.js';

const clash = (key, isFolder = false, more = {}) => ({ key, folders: isFolder, ...more });

test('everybody is asked once, and never about what is not in the way any more', async () => {
  const clashes = [
    clash('a.txt'),
    clash('Set', true),
    clash('Set/in', true),
    clash('Set/in/x'),
    clash('Set/y'),
    clash('Other', true),
    clash('Other/z'),
  ];
  const asked = [];
  const answers = { 'a.txt': 'skip', Set: 'merge', 'Set/in/x': 'replace', Other: 'both' };
  const choices = await chooseAll(clashes, ({ key }, more) => {
    asked.push([key, more]);
    return { choice: answers[key], all: key === 'Set/in/x' };
  });
  assert.deepEqual(asked, [
    ['a.txt', 0],
    ['Set', 1],
    ['Set/in/x', 1],
    ['Other', 0],
  ]);
  assert.deepEqual(choices, {
    ...{ '*/': 'merge', '*': 'replace', 'a.txt': 'skip', Set: 'merge', 'Set/in': 'merge' },
    ...{ 'Set/in/x': 'replace', 'Set/y': 'replace', Other: 'both' },
  });
  assert.equal(await chooseAll(clashes, () => null), null);
});

test('two files with different ends can be told apart, also when Files hides the ends', () => {
  prefs.filesEndings = false;
  const files = ['Plan.txt', 'Plan.md'].map((name) => ({ name, kind: 'text' }));
  assert.deepEqual(files.map(titleOf), ['Plan', 'Plan']);
  assert.deepEqual(files.map(fullTitleOf), ['Plan.txt', 'Plan.md']);
  assert.equal(fullTitleOf({ name: 'Notes.desktop', kind: 'launcher' }), 'Notes');
  prefs.filesEndings = true;
});

test('a folder of the system is not replaced along with others', async () => {
  const asked = [];
  await chooseAll([clash('One', true), clash('Music', true, { fixed: true })], ({ key }) => {
    asked.push(key);
    return { choice: 'replace', all: true };
  });
  assert.deepEqual(asked, ['One', 'Music']);
});

test('the time that is left follows the speed, and a rest does not count', () => {
  const show = makeGauge(1000e6);
  assert.equal(show({ bytes: 0 }, 0).line, '0 bytes of 1.0 GB');
  assert.equal(show({ bytes: 100e6 }, 1).line, '100 MB of 1.0 GB · About 10 seconds left');
  assert.equal(show({ bytes: 100e6, rests: true }, 2).line, 'Paused');
  show({ bytes: 100e6 }, 500);
  const { percent, line } = show({ bytes: 200e6 }, 501);
  assert.equal(line, '200 MB of 1.0 GB · About 10 seconds left');
  assert.equal(percent, 20);
  assert.equal(show({ bytes: 1000e6 }, 510).line, 'Finishing…');
  assert.equal(makeGauge(0)({ bytes: 0 }, 1).percent, 0);
});

test('samples merge, are replaced and come back', async () => {
  const [first] = folders.pictures.items;
  const batch = newBatch();
  carrySamples('copy', [refOf('pictures', first)], 'documents', {}, batch);
  const copy = folders.documents.items.at(-1);
  assert.equal(copy.name, first.name);
  renameItem(refOf('documents', copy), 'plan.png');
  renameItem(refOf('pictures', first), 'plan.png');

  const { clashes } = planSamples('move', [refOf('pictures', first)], 'documents');
  assert.deepEqual(
    clashes.map(({ key, folders: both }) => [key, both]),
    [['plan.png', false]],
  );
  const names = () => folders.documents.items.map((item) => item.name);
  const before = names();
  const work = newBatch();
  carrySamples('move', [refOf('pictures', first)], 'documents', { 'plan.png': 'replace' }, work);
  assert.deepEqual(names(), before);
  assert.equal(findItem(refOf('documents', copy)), null, 'the old one was moved to the Trash');
  for (const step of [...work.steps].reverse()) await reverse(step, newBatch());
  assert.deepEqual(names(), before);
  assert.ok(folders.pictures.items.some(({ name }) => name === 'plan.png'));
});
