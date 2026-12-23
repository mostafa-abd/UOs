/** Universal OS itself, with a computer that only pretends. Runs in a process of its own. */
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

const calls = [];
const answers = {};
const listeners = {};
globalThis.host = {
  system: true,
  on: (event, listener) => (listeners[event] = listener),
  call: async (name, ...args) => {
    calls.push([name, ...args]);
    const answer = answers[name];
    return typeof answer === 'function' ? answer(...args) : (answer ?? null);
  },
};
answers.about = { memoryKb: 7_900_000 };
answers['apps.list'] = [];

const { prefs } = await import('../shell/src/core/prefs.js');
const { computerKnown, computerMemory } = await import('../shell/src/data/computer.js');
const { catalog, findApp, rate } = await import('../shell/src/data/catalog.js');
const { otherVersions, searchStore } = await import('../shell/src/data/live-apps.js');
const { fetchThroughSystem, webCatalog, webPage } =
  await import('../shell/src/data/real-stores.js');
const { installApp, isReal, openApp, removeApp, syncApps } =
  await import('../shell/src/data/real-apps.js');
const { flathubId, shellId, storeId } = await import('../shell/src/data/store-ids.js');

const vlc = {
  id: 'org.videolan.VLC',
  name: 'VLC <b>',
  about: 'Plays',
  icon: '/home/live/a "b" #1.png',
  window: 'vlc',
};

beforeEach(async () => {
  answers['apps.list'] = [];
  prefs.installed = [];
  await syncApps();
  calls.length = 0;
});

test('samples of the catalog have the names of the real apps', () => {
  for (const { id, source } of catalog) {
    if (source === 'linux') assert.ok(flathubId(id), id);
    if (source === 'web') assert.equal(findApp(id).page, webPage(id), id);
    assert.equal(shellId(storeId(id)), id);
  }
  assert.equal(new Set(webCatalog.map(({ id }) => webPage(id))).size, webCatalog.length);
});

test('installed apps come from the computer, and removed ones disappear', async () => {
  prefs.installed = ['krita', 'wa', 'npp'];
  answers['apps.list'] = [vlc, { id: 'org.example.New', name: 'New' }];
  await syncApps();
  assert.deepEqual(prefs.installed, ['wa', 'vlc', 'linux-org.example.New']);
  assert.equal(findApp('vlc').name, 'VLC b');
  assert.equal(findApp('vlc').image, 'file:///home/live/a%20%22b%22%20%231.png');
  answers['apps.list'] = [];
  await syncApps();
  assert.deepEqual(prefs.installed, ['wa']);
  assert.equal(findApp('vlc').name, 'VLC');
});

test('an app is installed for real, and the progress never runs back', async () => {
  const seen = [];
  answers['apps.install'] = async (id) => {
    for (const percent of [10, 60, 40, 100]) listeners.progress({ id, percent });
    answers['apps.list'] = [vlc];
  };
  await installApp('vlc', (percent) => seen.push(percent));
  assert.deepEqual(seen, [10, 60, 60, 100]);
  assert.deepEqual(prefs.installed, ['vlc']);
  await openApp('vlc');
  assert.deepEqual(calls.at(-1), ['apps.launch', 'org.videolan.VLC']);

  answers['apps.install'] = () => Promise.reject(new Error('There is not enough free space'));
  await assert.rejects(
    installApp('gimp', () => {}),
    /free space/,
  );
  assert.deepEqual(prefs.installed, ['vlc']);
});

test('web apps open only addresses of our own list', async () => {
  await installApp('wa', () => {});
  await openApp('wa');
  assert.deepEqual(calls.at(-1), ['web.open', 'https://web.whatsapp.com/', true]);
  assert.equal(findApp('wa').page, 'https://web.whatsapp.com/');
  await removeApp('wa');
  assert.deepEqual(prefs.installed, []);
  await assert.rejects(openApp('web-evil'), /not known/);
  await assert.rejects(
    installApp('web-evil', () => {}),
    /not known/,
  );
  await assert.rejects(openApp('npp'), /cannot start/);
});

test('the shell knows which apps have windows of their own', async () => {
  answers['apps.list'] = [vlc];
  await syncApps();
  assert.equal(findApp('vlc').window, 'vlc');
  assert.ok(['vlc', 'browser', 'terminal'].every(isReal));
  assert.ok(!isReal('files') && !isReal('gimp'));
  await openApp('terminal');
  assert.deepEqual(calls.at(-1), ['apps.launch', 'terminal']);
});

test('nothing is called tested, and other systems are not ready', async () => {
  await computerKnown;
  assert.equal(computerMemory(), 8);
  for (const app of catalog) assert.notEqual(rate(app).level, 'ok', app.id);
  assert.equal(rate(findApp('vlc')).label, 'Not tested yet');
  assert.match(rate(findApp('blender')).reason, /slow/);
  assert.equal(rate(findApp('npp')).label, 'Not ready yet');
});

test('the stores are asked through the system', async () => {
  const hit = { app_id: 'org.videolan.VLC', name: 'VLC', developer_name: 'VideoLAN' };
  const telegram = { app_id: 'org.telegram.desktop', name: 'Telegram', developer_name: 'T' };
  answers['web.fetch'] = () => ({ status: 200, text: JSON.stringify({ hits: [hit, telegram] }) });
  const [first] = await searchStore('linux', 'vlc');
  assert.equal(first.id, 'vlc');
  const [name, url, options] = calls.at(-1);
  assert.deepEqual([name, url], ['web.fetch', 'https://flathub.org/api/v2/search']);
  assert.equal(options.redirect, 'follow');
  assert.equal(JSON.parse(options.body).query, 'vlc');
  assert.deepEqual(
    (await otherVersions('tg')).map(({ id }) => id),
    ['linux-org.telegram.desktop'],
  );
  answers['web.fetch'] = () => ({ status: 404, text: '' });
  assert.equal((await fetchThroughSystem('https://a.example/')).ok, false);
  answers['web.fetch'] = () => Promise.reject(new Error('There is no internet connection'));
  await assert.rejects(searchStore('linux', 'another'), /no internet/);
});
