import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fullPath, pageAddress, typedPath, writtenPath } from '../shell/src/data/typed-path.js';
import {
  carryEntries,
  entryFor,
  entryOf,
  nameOfEntry,
  pathOfEntry,
  placeOfEntry,
  putEntries,
} from '../shell/src/data/sidebar-places.js';

test('reads a path as people write it', () => {
  assert.equal(typedPath('~'), '');
  assert.equal(typedPath('~/Documents/Work'), 'Documents/Work');
  assert.equal(typedPath('  "~/My Films/" '), 'My Films/');
  assert.equal(typedPath('plan.txt', 'Documents'), 'Documents/plan.txt');
  assert.equal(typedPath('../Music', 'Documents/Work'), 'Documents/Music');
  assert.equal(typedPath('../../../..', 'Documents'), '');
  assert.equal(typedPath('/etc/passwd'), null, 'Files does not show the system');
});

test('writes a path as people read it', () => {
  assert.equal(writtenPath(''), '~');
  assert.equal(writtenPath('Documents/plan.txt'), '~/Documents/plan.txt');
  assert.equal(fullPath('Documents/plan.txt'), '~/Documents/plan.txt');
});

test('knows the address of a server', () => {
  assert.ok(pageAddress('smb://server/films'));
  assert.ok(pageAddress('davs://example.org/files'));
  assert.ok(!pageAddress('~/smb://'));
  assert.ok(!pageAddress('https://example.org'));
});

test('remembers folders of the sidebar by name or path', () => {
  assert.equal(entryOf('documents'), 'documents');
  assert.equal(placeOfEntry('documents'), 'documents');
  assert.equal(nameOfEntry('documents'), 'Documents');
  assert.equal(entryFor('Documents/Work'), '~/Documents/Work');
  assert.equal(pathOfEntry('~/Documents/Work'), 'Documents/Work');
  assert.equal(pathOfEntry('disk:Gone/Films'), null, 'the disk is not plugged in');
  assert.equal(nameOfEntry('disk:Gone/Films'), 'Films');
});

test('puts favourites where they were dropped', () => {
  const list = ['a', 'b', 'c'];
  assert.deepEqual(putEntries(list, ['x'], 1), ['a', 'x', 'b', 'c']);
  assert.deepEqual(putEntries(list, ['a'], 3), ['b', 'c', 'a'], 'one that is there moves');
  assert.deepEqual(putEntries(list, ['c', 'x']), ['a', 'b', 'c', 'x']);
});

test('favourites follow a folder that gets another name', () => {
  const list = ['documents', '~/Work', '~/Work/Deep', '~/Workshop'];
  assert.deepEqual(carryEntries(list, 'Work', 'Old/Work'), [
    'documents',
    '~/Old/Work',
    '~/Old/Work/Deep',
    '~/Workshop',
  ]);
});
