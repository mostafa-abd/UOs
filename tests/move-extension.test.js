import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import arabic from '../migration/extension/ar.js';
import { browserName, collect, fileName } from '../migration/extension/collect.js';
import { lock } from '../migration/extension/lock.js';
import { open } from './helpers/read-uosmove.js';

const folder = new URL('../migration/extension/', import.meta.url);
const read = (name) => readFileSync(new URL(name, folder), 'utf8');

const cookie = (name, more) => ({ name, value: `${name}-value`, domain: 'site.example', ...more });
/** The interfaces of a browser as far as the extension uses them. */
const api = {
  cookies: {
    getAllCookieStores: async () => [{ id: '0' }, { id: '1' }, { id: '7' }],
    getAll: async ({ storeId, partitionKey }) => {
      assert.deepEqual(partitionKey, {});
      assert.notEqual(storeId, '1', 'the store of private windows');
      return [cookie(`c${storeId}`, { storeId, partitionKey: { topLevelSite: 'https://a.test' } })];
    },
  },
  bookmarks: {
    getTree: async () => [{ id: '0', children: [{ title: 'صفحة', url: 'https://a.test/' }] }],
  },
  history: {
    search: async ({ text, startTime, maxResults }) => {
      assert.deepEqual([text, startTime], ['', 0]);
      assert.ok(maxResults > 1e9);
      const own = { url: 'chrome-extension://me/page.html' };
      return [{ url: 'https://a.test/', visitCount: 3 }, own];
    },
  },
  management: {
    getAll: async () => [
      { id: 'me', name: 'Move', enabled: true, type: 'extension' },
      { id: 'one', name: 'One', enabled: false, type: 'extension', permissions: ['tabs'] },
      { id: 'dark', name: 'Dark', enabled: true, type: 'theme' },
    ],
  },
  runtime: { id: 'me' },
};

test('the file holds what the design says, and opens with the password', async () => {
  const data = await collect(api, 'edge', 'العمل "1"');
  assert.deepEqual(Object.keys(data), [
    'version',
    'browser',
    'profile',
    'cookies',
    'bookmarks',
    'history',
    'extensions',
  ]);
  assert.deepEqual(
    data.cookies.map(({ name }) => name),
    ['c0', 'c7'],
  );
  assert.deepEqual(data.history, [{ url: 'https://a.test/', visitCount: 3 }]);
  assert.deepEqual(data.extensions, [{ id: 'one', name: 'One', enabled: false }]);
  const file = Buffer.from(await lock(data, 'كلمة مرور طويلة'));
  assert.deepEqual(open(file, 'كلمة مرور طويلة'), data);
  for (const word of ['c0-value', 'site.example', 'a.test']) assert.ok(!file.includes(word), word);
});

test('a wrong password and a changed byte are refused, wherever it is', async () => {
  const file = Buffer.from(await lock({ version: 1 }, 'the right password'));
  assert.throws(() => open(file, 'the wrong password'), /password is wrong/);
  // In the salt, the nonce, the data and the last part.
  for (const place of [8, 30, 40, file.length - 1]) {
    const changed = Buffer.from(file);
    changed[place] ^= 1;
    assert.throws(() => open(changed, 'the right password'), /was changed/, `byte ${place}`);
  }
  assert.throws(() => open(Buffer.concat([Buffer.from('X'), file.subarray(1)]), 'x'), /Not a file/);
  assert.throws(() => open(file.subarray(0, 40), 'x'), /Not a file/);
});

test('each profile has a file name of its own', () => {
  assert.equal(fileName('edge', ''), 'edge.uosmove');
  assert.equal(fileName('chrome', 'Person 1'), 'chrome - Person 1.uosmove');
  assert.equal(fileName('chrome', 'العمل: a/b'), 'chrome - العمل_ a_b.uosmove');
});

test('two files are never locked the same way', async () => {
  const [a, b] = await Promise.all([
    lock({ version: 1 }, 'same words'),
    lock({ version: 1 }, 'same words'),
  ]);
  assert.notDeepEqual(a.slice(8, 24), b.slice(8, 24));
  assert.notDeepEqual(a.slice(24, 36), b.slice(24, 36));
});

test('it knows Edge, Brave and Chrome', () => {
  const brands = (...names) => ({ userAgentData: { brands: names.map((brand) => ({ brand })) } });
  assert.equal(browserName(brands('Chromium', 'Microsoft Edge')), 'edge');
  assert.equal(
    browserName({ userAgent: 'Mozilla/5.0 Chrome/159.0 Safari/537.36 Edg/159.0' }),
    'edge',
  );
  assert.equal(browserName({ ...brands('Chromium', 'Brave'), brave: {} }), 'brave');
  assert.equal(browserName(brands('Chromium', 'Google Chrome')), 'chrome');
});

test('it asks for no more than it needs and cannot reach the network', () => {
  const manifest = JSON.parse(read('manifest.json'));
  assert.equal(manifest.manifest_version, 3);
  assert.deepEqual(manifest.permissions, ['bookmarks', 'cookies', 'history', 'management']);
  assert.equal(manifest.incognito, 'not_allowed');
  assert.ok(!manifest.content_scripts && !manifest.externally_connectable);
  const policy = manifest.content_security_policy.extension_pages;
  assert.match(policy, /default-src 'none'/);
  assert.match(policy, /connect-src 'none'/);
  assert.doesNotMatch(policy, /https?:|unsafe|\*/);
  for (const name of readdirSync(folder).filter((file) => /\.(js|html|css)$/.test(file))) {
    const text = read(name);
    assert.doesNotMatch(
      text,
      /fetch\(|XMLHttpRequest|WebSocket|sendBeacon|importScripts|console\./,
      name,
    );
    assert.doesNotMatch(
      text,
      /https?:\/\/|localStorage|chrome\.(storage|scripting|debugger|downloads)/,
      name,
    );
  }
});

test('every text of the page has an Arabic one', () => {
  const page = read('page.html').replace(
    /<head>[^]*<\/head>|<button id="language"[^]*?<\/button>/g,
    '',
  );
  const texts = page.split(/<[^>]*>/).map((text) => text.replace(/\s+/g, ' ').trim());
  const said = [...read('page.js').matchAll(/\b(?:say|t)\(\s*'([^']+)'/g)].map(([, text]) => text);
  assert.ok(said.length >= 6);
  const used = new Set([...texts.filter(Boolean), ...said]);
  for (const text of used) assert.ok(arabic[text], text);
  assert.deepEqual(
    Object.keys(arabic).filter((text) => !used.has(text)),
    [],
  );
});
