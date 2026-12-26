import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import arabic from '../system/src/moving/put/ar.js';
import { detailsOf, open, putCookies } from '../system/src/moving/put/rules.js';

const read = (name) =>
  readFileSync(new URL(`../system/src/moving/put/${name}`, import.meta.url), 'utf8');
const NOW = 1_000_000;

/** The same file that "Move to Universal OS" writes, with fewer rounds. */
async function close(data, password, rounds) {
  const text = new TextEncoder();
  const head = new Uint8Array(36);
  head.set(text.encode('UOSMOVE1'));
  webcrypto.getRandomValues(head.subarray(8));
  const { subtle } = webcrypto;
  const secret = await subtle.importKey('raw', text.encode(password), 'PBKDF2', false, [
    'deriveKey',
  ]);
  const key = await subtle.deriveKey(
    { name: 'PBKDF2', hash: 'SHA-256', salt: head.slice(8, 24), iterations: rounds },
    secret,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt'],
  );
  const lock = { name: 'AES-GCM', iv: head.slice(24), additionalData: head };
  const closed = await subtle.encrypt(lock, key, text.encode(JSON.stringify(data)));
  return Uint8Array.from([...head, ...new Uint8Array(closed)]);
}

const cookie = (more) => ({
  name: 'a',
  value: '1',
  domain: 'site.example',
  hostOnly: true,
  path: '/',
  secure: true,
  httpOnly: true,
  sameSite: 'lax',
  session: false,
  expirationDate: NOW + 100,
  ...more,
});

test('only the right password opens the file, and a changed file stays closed', async () => {
  const file = await close({ version: 1, cookies: [] }, 'كلمة é', 3);
  assert.deepEqual(await open(file, 'كلمة é', 3), { version: 1, cookies: [] });
  assert.equal(await open(file, 'another', 3), null);
  for (const at of [9, 30, file.length - 1]) {
    const changed = file.slice();
    changed[at] ^= 1;
    assert.equal(await open(changed, 'كلمة é', 3), null);
  }
  assert.equal(await open(new Uint8Array(3), 'x', 3), null);
  assert.equal(await open(new TextEncoder().encode('x'.repeat(80)), 'x', 3), null);
});

test('a cookie keeps all of its rules', () => {
  assert.deepEqual(detailsOf(cookie(), NOW), {
    url: 'https://site.example/',
    name: 'a',
    value: '1',
    path: '/',
    secure: true,
    httpOnly: true,
    sameSite: 'lax',
    expirationDate: NOW + 100,
  });
  const wide = detailsOf(cookie({ domain: '.site.example', hostOnly: false, secure: false }), NOW);
  assert.equal(wide.domain, '.site.example');
  assert.equal(wide.url, 'http://site.example/');
  const short = detailsOf(cookie({ session: true, expirationDate: undefined }), NOW);
  assert.ok(!('expirationDate' in short));
  const inside = cookie({ partitionKey: { topLevelSite: 'https://top.example' } });
  assert.deepEqual(detailsOf(inside, NOW).partitionKey, { topLevelSite: 'https://top.example' });
  assert.equal(detailsOf(cookie({ expirationDate: NOW }), NOW), null);
});

test('the browser is asked afterwards which cookies it has', async () => {
  const jar = [];
  const cookies = {
    async set(details) {
      if (details.name === 'refused') throw new Error('no');
      // One that the browser changes is not kept.
      const value = details.name === 'cut' ? '' : details.value;
      jar.push({ ...details, value, domain: details.domain ?? new URL(details.url).hostname });
    },
    async getAll(filter) {
      assert.deepEqual(filter, { partitionKey: {} });
      return jar;
    },
  };
  const all = [
    cookie(),
    cookie({ name: 'refused' }),
    cookie({ name: 'cut', domain: 'other.example' }),
    cookie({ domain: '.good.example', hostOnly: false, session: true }),
    cookie({ name: 'old', expirationDate: 1 }),
  ];
  assert.deepEqual(await putCookies({ cookies }, all, NOW), {
    ended: 1,
    short: true,
    sites: [
      { site: 'site.example', wanted: 2, kept: 1 },
      { site: 'other.example', wanted: 1, kept: 0 },
      { site: 'good.example', wanted: 1, kept: 1 },
    ],
  });
});

test('every text of the page has Arabic words, and the page asks for nothing outside', () => {
  const plain = (text) => text.replace(/\s+/g, ' ').trim();
  const texts = [...read('page.html').matchAll(/>([^<>]+)</g)].map(([, text]) => plain(text));
  const said = [...read('page.js').matchAll(/\bt\(\s*'([^']+)'/g)].map(([, text]) => text);
  const all = [...texts, ...said].filter(Boolean);
  assert.ok(all.length > 25);
  assert.deepEqual(
    all.filter((text) => !arabic[text]),
    [],
  );
  const used = Object.keys(arabic).filter((text) => !all.includes(text));
  assert.deepEqual(used, []);
  const manifest = JSON.parse(read('manifest.json'));
  assert.deepEqual(manifest.permissions, ['bookmarks', 'cookies', 'history']);
  assert.match(manifest.content_security_policy.extension_pages, /default-src 'none'/);
  for (const name of ['page.html', 'page.js', 'rules.js', 'open.js', 'page.css'])
    assert.doesNotMatch(read(name).replace('`http${', ''), /https?:|localStorage|chrome\.storage/);
});
