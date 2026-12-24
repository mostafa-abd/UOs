import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  baseName,
  formats,
  hasInside,
  isArchive,
  isBomb,
  languagesOf,
  leftOut,
  nameFor,
  partSizes,
  problemOf,
  sampleFind,
  sampleList,
  timeLeft,
  wayInside,
} from '../shell/src/data/archives.js';

test('archives are known by the end of their name', () => {
  for (const name of ['a.zip', 'A.ZIP', 'b.tar.gz', 'c.part2.rar', 'd.7z.001', 'e.r00', 'صور.rar'])
    assert.ok(isArchive(name), name);
  for (const name of ['zip', 'a.txt', 'a.zip.txt', 'a.jar', 'report.docx', 'a.mp3'])
    assert.ok(!isArchive(name), name);
  assert.ok(hasInside('app.apk') && hasInside('Letter.docx') && !hasInside('a.exe'));
});

// The bridge has the same list, see system/src/archives/look.rs.
test('a folder is called like its archive', () => {
  for (const [name, base] of [
    ['Photos.zip', 'Photos'],
    ['a.tar.gz', 'a'],
    ['a.TGZ', 'a'],
    ['Film.part01.rar', 'Film'],
    ['x.7z.001', 'x'],
    ['v1.2.zip', 'v1.2'],
    ['old.r00', 'old'],
    ['notes.txt.gz', 'notes.txt'],
    ['صور.rar', 'صور'],
    ['stars.zip', 'stars'],
  ])
    assert.equal(baseName(name), base, name);
});

test('a new archive gets a name from what is in it', () => {
  assert.equal(nameFor([{ name: 'Letter.odt', kind: 'file' }]), 'Letter');
  assert.equal(nameFor([{ name: 'v1.2', kind: 'folder' }]), 'v1.2');
  assert.equal(nameFor([{ name: '.hidden', kind: 'file' }]), '.hidden');
  assert.equal(nameFor([{ name: 'a' }, { name: 'b' }]), 'Archive');
});

test('options that cannot work say why', () => {
  const options = { name: 'a', format: 'zip', password: '', again: '' };
  assert.equal(problemOf(options), '');
  assert.match(problemOf({ ...options, name: '' }), /name/);
  assert.match(problemOf({ ...options, name: 'a/b' }), /slash/);
  assert.match(problemOf({ ...options, password: 'a', again: 'b' }), /same/);
  assert.match(problemOf({ ...options, password: 'سر', again: 'سر' }), /Latin/);
  assert.equal(problemOf({ ...options, format: '7z', password: 'سر', again: 'سر' }), '');
  assert.equal(problemOf({ ...options, password: 'a b"$', again: 'a b"$' }), '');
});

test('the time that is left is told roughly, and only when it is known', () => {
  assert.equal(timeLeft(0, 100), '');
  assert.equal(timeLeft(50, 1), '');
  assert.equal(timeLeft(95, 60), 'A few seconds left');
  assert.equal(timeLeft(50, 31), 'About 40 seconds left');
  assert.equal(timeLeft(50, 65), 'About a minute left');
  assert.equal(timeLeft(10, 60), 'About 9 minutes left');
  assert.equal(timeLeft(5, 600), 'About 3 hours left');
});

test('only an archive that grows without measure is a question', () => {
  assert.ok(isBomb({ size: 4.5e15, packed: 42_000 }));
  assert.ok(!isBomb({ size: 9e9, packed: 8e9 }));
  assert.ok(!isBomb({ size: 1e6, packed: 100 }));
});

test('the languages of the user come from the keyboard and the browser', () => {
  assert.equal(languagesOf(['us', 'ara'], ['en-US', 'de']), 'en ar de');
});

test('what was left out is told', () => {
  assert.equal(leftOut({ missed: [], unsafe: 0 }), '');
  assert.equal(leftOut({ missed: ['a'], unsafe: 0 }), '“a” is damaged and was left out.');
  assert.equal(
    leftOut({ missed: ['a', 'b'], unsafe: 2 }),
    '2 damaged items were left out. 2 links that lead to other places were left out.',
  );
});

test('the way inside an archive has a step for each folder', () => {
  assert.deepEqual(wayInside('a.zip', ''), [['', 'a.zip']]);
  assert.deepEqual(wayInside('a.zip', 'x/y'), [
    ['', 'a.zip'],
    ['x', 'x'],
    ['x/y', 'y'],
  ]);
});

test('the sample can be walked through and searched', () => {
  assert.deepEqual(
    sampleList('').map(({ name }) => name),
    ['Pictures', 'Tickets', 'List.txt'],
  );
  assert.equal(sampleList('Pictures').length, 3);
  assert.deepEqual(
    sampleFind('TRAIN').map(({ path }) => path),
    ['Tickets/Train.pdf'],
  );
});

test('ZIP comes first, and only formats with passwords hide names', () => {
  assert.equal(formats[0].id, 'zip');
  assert.ok(formats.every(({ hides, password }) => !hides || password));
  // The bridge refuses smaller parts.
  assert.ok(partSizes.every(([size]) => size === 0 || size >= 1e6));
});
