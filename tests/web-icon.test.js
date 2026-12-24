import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findIcons, iconsInManifest, iconsInPage, isPublic } from '../stores/web-icon.js';
import { webApps, webId } from '../stores/web-apps.js';
import { webPictures } from '../stores/web-icons.js';

const page = 'https://chat.example.com/app/';

test('icons are found in the links of a page, with any order and quoting', () => {
  const { icons, manifest } = iconsInPage(
    `<LINK href='/touch.png' rel="apple-touch-icon"><link rel="shortcut icon" href=/favicon.ico>
     <link rel="icon" sizes="16x16 192x192" href="//cdn.example.com/a.png?x=1&amp;y=2">
     <link rel="manifest" href="site.webmanifest"><link rel="stylesheet" href="a.css">`,
    page,
  );
  assert.deepEqual(icons, [
    { url: 'https://chat.example.com/touch.png', kind: 'apple', size: 180 },
    { url: 'https://chat.example.com/favicon.ico', kind: 'icon', size: 32 },
    { url: 'https://cdn.example.com/a.png?x=1&y=2', kind: 'icon', size: 192 },
  ]);
  assert.equal(manifest, 'https://chat.example.com/app/site.webmanifest');
});

test('icons of a manifest know their size, and one-colored ones are left out', () => {
  const text = JSON.stringify({
    icons: [
      { src: '/a.png', sizes: '192x192' },
      { src: '/b.svg', sizes: 'any', purpose: 'maskable' },
      { src: '/c.png', purpose: 'monochrome' },
      { sizes: '1x1' },
    ],
  });
  assert.deepEqual(iconsInManifest(text, page), [
    { url: 'https://chat.example.com/a.png', kind: 'app', size: 192 },
    { url: 'https://chat.example.com/b.svg', kind: 'maskable', size: 512 },
  ]);
});

test('the best icon comes first, and there is always a guess', async () => {
  const files = {
    [page]: '<link rel="icon" href="/tiny.png" sizes="32x32"><link rel="manifest" href="/m.json">',
    'https://chat.example.com/m.json': '{"icons":[{"src":"/large.png","sizes":"512x512"}]}',
  };
  const guesses = ['https://chat.example.com/apple-touch-icon.png'];
  const icons = await findIcons(page, async (url) => files[url]);
  assert.equal(icons[0], 'https://chat.example.com/large.png');
  assert.ok(icons.includes(guesses[0]) && icons.at(-1).endsWith('/favicon.ico'));
  files['https://chat.example.com/m.json'] = 'not json';
  assert.equal((await findIcons(page, async (url) => files[url]))[0], guesses[0]);
});

test('a page cannot lead to the own network or to other kinds of addresses', () => {
  for (const url of [
    'http://example.com/a.png',
    'https://127.0.0.1/a.png',
    'https://[::1]/a.png',
    'https://localhost/a.png',
    'https://router.local/a.png',
    'https://example.com:8443/a.png',
    'https://user@example.com/a.png',
    'file:///etc/passwd',
    'data:image/png;base64,AA',
  ])
    assert.ok(!isPublic(url), url);
  assert.ok(isPublic('https://example.com/a.png'));
  const { icons } = iconsInPage('<link rel="icon" href="https://192.168.1.1/a.png">', page);
  assert.deepEqual(icons, []);
});

test('every web app of the Store has a picture', () => {
  for (const [name] of webApps) {
    const [url, shape] = webPictures[webId(name)] ?? [];
    assert.ok(url && isPublic(url), name);
    assert.ok(['full', 'loose'].includes(shape), name);
  }
});
