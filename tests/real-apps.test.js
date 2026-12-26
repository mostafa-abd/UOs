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
const { setTests, testOf } = await import('../shell/src/data/tested.js');
const { otherVersions, searchStore } = await import('../shell/src/data/live-apps.js');
const { fetchThroughSystem, webCatalog, webPage } =
  await import('../shell/src/data/real-stores.js');
const {
  getWindowsSupport,
  installApp,
  isReal,
  onInstallerStep,
  openApp,
  removeApp,
  withLastTabs,
  runInstaller,
  syncApps,
  weighApp,
} = await import('../shell/src/data/real-apps.js');
const { appName, iconFor } = await import('../shell/src/data/apps.js');
const { idOfWindow } = await import('../shell/src/data/window-owner.js');
const { flathubId, shellId, storeId } = await import('../shell/src/data/store-ids.js');

const vlc = {
  id: 'org.videolan.VLC',
  name: 'VLC <b>',
  about: 'Plays',
  icon: '/home/live/a "b" #1.png',
  window: 'vlc',
};

const editor = {
  id: 'win-npp',
  name: 'Notepad++ <i>',
  icon: '/home/live/win-npp.png',
  window: 'notepad++.exe',
  with: ['Plugin <b>'],
  from: 'Notepad++.Notepad++',
};

beforeEach(async () => {
  answers['apps.list'] = [];
  answers['wine.list'] = [];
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

test('the terminal gets its tabs back once', async () => {
  withLastTabs('terminal');
  withLastTabs('vlc');
  await openApp('terminal');
  assert.deepEqual(calls.at(-1), ['terminal.again']);
  await openApp('terminal');
  assert.deepEqual(calls.at(-1), ['apps.launch', 'terminal']);
});

test('web apps open only addresses of our own list', async () => {
  answers['icons.keep'] = '/home/a/icons/web-whatsapp.png';
  await installApp('wa', () => {});
  await openApp('wa');
  assert.deepEqual(calls.at(-1), [
    'web.launch',
    'https://web.whatsapp.com/',
    'web-whatsapp',
    'WhatsApp Web',
  ]);
  assert.equal(findApp('wa').page, 'https://web.whatsapp.com/');
  prefs.dock = ['files', 'wa', 'notes'];
  answers['web.remove'] = { freed: 0, later: true };
  assert.deepEqual(await removeApp('wa'), { freed: 0, later: true });
  assert.deepEqual(calls.at(-1), ['web.remove', 'web-whatsapp']);
  assert.deepEqual(prefs.installed, []);
  assert.deepEqual(prefs.dock, ['files', 'notes']);
  prefs.dock = null;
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

test('only what was tested is said to work, and other systems are not promised', async () => {
  await computerKnown;
  assert.equal(computerMemory(), 8);
  for (const app of catalog)
    assert.equal(rate(app).level === 'ok', Boolean(testOf(app.id)?.works), app.id);
  assert.match(rate(findApp('vlc')).label, /^Works/);
  setTests({ version: 1, apps: {} });
  assert.equal(rate(findApp('vlc')).level, '');
  assert.match(rate(findApp('npp')).label, /Wine/);
  assert.equal(rate(findApp('blender'), 1).label, 'May be slow on this computer');
  setTests({
    version: 1,
    apps: { 'winget-Notepad++.Notepad++': { result: 'fails', why: 'window', date: '2026-12-24' } },
  });
  assert.deepEqual(rate(findApp('npp')), {
    level: 'limited',
    label: 'Has problems',
    reason: 'it did not open a window',
  });
  setTests({ version: 1, apps: {} });
  assert.equal(rate(findApp('ps')).label, 'Not for this computer');
  assert.equal(rate(findApp('val')).label, 'Not supported');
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

test('Windows programs are apps like all others', async () => {
  answers['apps.list'] = [vlc];
  answers['wine.list'] = [editor];
  await syncApps();
  assert.deepEqual(prefs.installed, ['vlc', 'win-npp']);
  const app = findApp('win-npp');
  assert.deepEqual([app.name, app.source, app.with], ['Notepad++ i', 'windows', ['Plugin b']]);
  assert.match(rate(app).label, /Wine/);
  assert.equal(app.from, 'winget-Notepad++.Notepad++');
  assert.ok(isReal('win-npp'));
  await openApp('win-npp');
  assert.deepEqual(calls.at(-1), ['wine.launch', 'win-npp']);

  answers['wine.launch'] = { running: true };
  await assert.rejects(openApp('win-npp'), { running: true });
  delete answers['wine.launch'];

  answers['wine.remove'] = () => void (answers['wine.list'] = []);
  await removeApp('win-npp');
  assert.ok(calls.some(([name, id]) => name === 'wine.remove' && id === 'win-npp'));
  assert.deepEqual(prefs.installed, ['vlc']);
});

test('windows of Wine belong to their program, and unknown ones have a name too', async () => {
  answers['wine.list'] = [editor];
  await syncApps();
  assert.equal(idOfWindow({ app: 'notepad++.exe' }), 'win-npp');
  assert.equal(idOfWindow({ app: 'Notepad++.exe' }), 'win-npp');
  const other = idOfWindow({ app: 'npp.8.6.Installer.x64.exe' });
  assert.equal(appName(other), 'Windows program');
  assert.ok(isReal(other) && !prefs.installed.includes(other));
  await assert.rejects(openApp(other), /cannot start/);
  assert.equal(appName('org.example.Unknown'), 'App');
  assert.match(iconFor('org.example.Unknown'), /^<img class="icon"/);
});

test('an installer is run by its path, and its programs appear when it is done', async () => {
  const steps = [];
  onInstallerStep(({ step }) => steps.push(step));
  answers['wine.run'] = async () => {
    listeners.wine({ step: 'prepare', id: 'win-npp' });
    listeners.wine({ step: 'install', id: 'win-npp' });
    answers['wine.list'] = [editor];
    return { installer: true, programs: [editor] };
  };
  const { programs } = await runInstaller('Downloads/npp setup.exe');
  assert.equal(programs.length, 1);
  assert.deepEqual(steps, ['prepare', 'install']);
  assert.ok(calls.some((asked) => asked.join() === 'wine.run,Downloads/npp setup.exe,false'));
  assert.deepEqual(prefs.installed, ['win-npp']);

  answers['wine.run'] = () => Promise.reject(new Error('Nothing was installed'));
  await assert.rejects(runInstaller('Downloads/x.exe'), /Nothing/);

  const seen = [];
  answers['wine.setup'] = async () => listeners.progress({ id: 'org.winehq.Wine', percent: 30 });
  await getWindowsSupport((percent) => seen.push(percent));
  assert.deepEqual(seen, [30]);
});

test('an app leaves with what the user chose, and an entry stays when it did not work', async () => {
  answers['apps.list'] = [vlc];
  answers['wine.list'] = [editor];
  await syncApps();
  answers['apps.weigh'] = { app: 5, data: 3, parts: 2 };
  assert.deepEqual(await weighApp('vlc'), { app: 5, data: 3, parts: 2 });
  assert.deepEqual(calls.at(-1), ['apps.weigh', 'org.videolan.VLC']);
  answers['apps.remove'] = () => Promise.reject(new Error('The disk is full'));
  await assert.rejects(removeApp('vlc'), /disk is full/);
  assert.ok(prefs.installed.includes('vlc'));

  answers['apps.remove'] = () => ((answers['apps.list'] = []), { freed: 8 });
  assert.deepEqual(await removeApp('vlc', { keep: true }), { freed: 8 });
  assert.ok(calls.some((one) => one.join() === 'apps.remove,org.videolan.VLC,true'));
  assert.deepEqual(prefs.installed, ['win-npp']);

  answers['wine.remove'] = () => ((answers['wine.list'] = []), { freed: 9, kept: 'Documents/N' });
  const answer = await removeApp('win-npp', { keep: true, support: true });
  assert.equal(answer.kept, 'Documents/N');
  assert.ok(calls.some((one) => one.join() === 'wine.remove,win-npp,true,true'));
  assert.deepEqual(prefs.installed, []);
});

test('Android itself is only offered with the last app of the user', async () => {
  const android = (name) => ({ package: name, name, icon: null });
  answers['android.status'] = { google: true, free: { disk: 1 }, play: { disk: 2 } };
  answers['android.list'] = ['com.android.vending', 'org.a.One', 'org.a.Two'].map(android);
  await syncApps();
  assert.equal((await weighApp('android-org.a.One')).support, undefined);
  answers['android.list'] = ['com.android.vending', 'org.a.One'].map(android);
  await syncApps();
  assert.equal((await weighApp('android-org.a.One')).support, 2);
  await removeApp('android-org.a.One');
  assert.ok(calls.some((one) => one.join() === 'android.remove,org.a.One'));
  await removeApp('android-org.a.One', { support: true });
  assert.ok(calls.some(([name]) => name === 'android.delete'));
  answers['android.list'] = [];
  await syncApps();
});

test('an app that a terminal installed is there without a restart', async () => {
  answers['apps.list'] = [vlc];
  assert.deepEqual(prefs.installed, []);
  listeners.apps({ changed: true });
  await new Promise((done) => setTimeout(done, 20));
  assert.deepEqual(prefs.installed, ['vlc']);
});
