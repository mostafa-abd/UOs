/** The icons of web apps on Universal OS, with a computer that only pretends. */
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

const calls = [];
const answers = {};
globalThis.host = {
  system: true,
  on() {},
  call: async (name, ...args) => {
    calls.push([name, ...args]);
    const answer = answers[name];
    if (answer === undefined) throw new Error('There is no internet connection');
    return typeof answer === 'function' ? answer(...args) : answer;
  },
};
globalThis.localStorage = { getItem: () => null, setItem() {} };

const { prefs } = await import('../shell/src/core/prefs.js');
const { keepWebIcons } = await import('../shell/src/data/web-app-icons.js');
const { iconFor } = await import('../shell/src/data/apps.js');
const { pictureFailed, pictureOf } = await import('../shell/src/data/app-pictures.js');
const { findApp } = await import('../shell/src/data/catalog.js');
const { webPictures } = await import('../stores/web-icons.js');

const app = { id: 'web-discord', store: 'web', source: 'web', name: 'Discord', live: true };
const known = webPictures['web-discord'][0];

beforeEach(() => {
  calls.length = 0;
  for (const name of Object.keys(answers)) delete answers[name];
  prefs.installed = ['vlc', 'web-discord'];
  prefs.liveApps = { 'web-discord': app };
});

test('the known icon is fetched once and then belongs to the app', async () => {
  answers['icons.keep'] = '/home/a/icons/web discord.png';
  await keepWebIcons();
  assert.deepEqual(calls, [['icons.keep', 'web-discord', [known]]]);
  assert.equal(findApp('web-discord').image, 'file:///home/a/icons/web%20discord.png');
  assert.equal(findApp('web-discord').name, 'Discord');
  await keepWebIcons();
  assert.equal(calls.length, 1);
});

test('when the known address is gone, the site is asked', async () => {
  answers['icons.keep'] = (id, urls) => {
    if (urls[0] === known) throw new Error('404');
    return '/icons/web-discord.webp';
  };
  answers['web.fetch'] = { status: 200, text: '<link rel="apple-touch-icon" href="/a.png">' };
  await keepWebIcons();
  const [, , urls] = calls.at(-1);
  assert.equal(urls[0], 'https://discord.com/a.png');
  assert.equal(findApp('web-discord').image, 'file:///icons/web-discord.webp');
});

test('without a network nothing changes, and the next start tries again', async () => {
  await keepWebIcons();
  assert.equal(findApp('web-discord').image, undefined);
  answers['icons.keep'] = '/icons/web-discord.png';
  await keepWebIcons();
  assert.ok(findApp('web-discord').image);
});

test('an app that was removed meanwhile does not come back', async () => {
  answers['icons.keep'] = () => {
    prefs.installed = [];
    prefs.liveApps = {};
    return '/icons/web-discord.png';
  };
  await keepWebIcons();
  assert.deepEqual(prefs.liveApps, {});
});

test('an app has its own picture first, then the known one, then its letter', () => {
  assert.match(iconFor('web-discord'), new RegExp(known.replace(/[.?]/g, '\\$&')));
  prefs.liveApps['web-discord'] = { ...app, image: 'file:///icons/a.png' };
  assert.equal(pictureOf(findApp('web-discord')).url, 'file:///icons/a.png');
  pictureFailed('file:///icons/a.png');
  assert.equal(pictureOf(findApp('web-discord')).url, known);
  pictureFailed(known);
  assert.equal(pictureOf(findApp('web-discord')), null);
  assert.match(iconFor('web-discord'), /^<img class="icon" src="data:image\/svg/);
});

test('a Linux app that is not installed has the icon that Flathub shows', () => {
  assert.match(pictureOf({ id: 'gimp' }).url, /flathub\.org\/.*\/org\.gimp\.GIMP\.png$/);
  assert.equal(pictureOf({ id: 'win-npp', name: 'Notepad++' }), null);
});
