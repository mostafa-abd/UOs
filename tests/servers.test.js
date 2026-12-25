import assert from 'node:assert/strict';
import test from 'node:test';
import { isOpenWay, kindOfAddress, serverKinds } from '../shell/src/data/servers.js';
import { pageAddress } from '../shell/src/data/typed-path.js';

test('the kind of a server is seen from its address', () => {
  for (const [text, kind] of [
    ['smb://nas/films', 'smb'],
    ['\\\\SERVER\\films', 'smb'],
    [' SFTP://host', 'sftp'],
    ['ssh://host', 'sftp'],
    ['https://cloud.example.org/dav', 'webdav'],
    ['ftps://host', 'ftp'],
    ['file:///etc', null],
    ['nas', null],
    ['', null],
  ])
    assert.equal(kindOfAddress(text), kind, text);
  for (const [kind, [, start]] of Object.entries(serverKinds))
    assert.equal(kindOfAddress(`${start}host`), kind);
});

test('ways that others can read are called so', () => {
  assert.ok(isOpenWay('http://nas/dav') && isOpenWay('ftp://nas'));
  assert.ok(!isOpenWay('https://nas') && !isOpenWay('smb://nas') && !isOpenWay('ftps://nas'));
});

test('an address of a server is not taken for a path', () => {
  assert.ok(pageAddress('smb://nas/films') && pageAddress('\\\\nas\\films'));
  assert.ok(!pageAddress('~/Documents') && !pageAddress('smb://') && !pageAddress('\\\\'));
});
