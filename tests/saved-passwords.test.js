import assert from 'node:assert/strict';
import { test } from 'node:test';
import { partsOf, samples, siteName } from '../shell/src/data/saved-passwords.js';

test('a web page is named as people say it', () => {
  assert.equal(siteName('https://www.example.com/login?x=1'), 'example.com');
  assert.equal(siteName('http://192.168.1.1/'), '192.168.1.1');
  assert.equal(siteName('android://abc@com.example/'), 'android://abc@com.example/');
  assert.equal(siteName('not an address'), 'not an address');
});

test('every saved password is in one part, and empty parts are left out', () => {
  const parts = partsOf(samples);
  assert.deepEqual(
    parts.map(({ title, list }) => [title, list.length]),
    [
      ['Web pages', 2],
      ['Wi-Fi', 2],
      ['Apps of Universal OS', 1],
    ],
  );
  assert.deepEqual(partsOf({}), []);
  const own = partsOf({
    own: [
      { kind: 'server', id: 7, name: 'NAS' },
      { kind: 'backup', id: '', name: '' },
    ],
  });
  assert.deepEqual(
    own[0].list.map(({ id, name }) => [id, name]),
    [
      ['', 'Backup'],
      ['7', 'NAS'],
    ],
  );
});

test('the search looks at names and users', () => {
  const found = (text) => partsOf(samples, text).flatMap(({ list }) => list.map(({ id }) => id));
  assert.deepEqual(found('MONA example.com'), ['w1', 'mona@example.com']);
  assert.deepEqual(found('café'), ['n2']);
  assert.deepEqual(found('nothing like it'), []);
});
