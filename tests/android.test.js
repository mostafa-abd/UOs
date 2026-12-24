/** Android apps, with a computer that only pretends. Runs in a process of its own. */
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

const calls = [];
const answers = {};
const listeners = {};
globalThis.host = {
  system: true,
  on(event, listener) {
    (listeners[event] ??= []).push(listener);
  },
  call: async (name, ...args) => {
    calls.push([name, ...args]);
    const answer = answers[name];
    return typeof answer === 'function' ? answer(...args) : (answer ?? null);
  },
};
answers.about = { memoryKb: 1_950_000 };

const { prefs } = await import('../shell/src/core/prefs.js');
const { computerKnown } = await import('../shell/src/data/computer.js');
const { canStart, findApp, rate } = await import('../shell/src/data/catalog.js');
const { getAndroid, installApk, isReal, openApp, removeApp, showInPlay, syncApps } =
  await import('../shell/src/data/real-apps.js');
const { appName, iconFor } = await import('../shell/src/data/apps.js');
const { androidId, shellId, storeId } = await import('../shell/src/data/store-ids.js');
const { idOfWindow } = await import('../shell/src/data/window-owner.js');

const fdroid = {
  id: 'android-org.fdroid.fdroid',
  package: 'org.fdroid.fdroid',
  name: 'F-Droid <img src=x onerror="alert(1)">',
  icon: '/home/live/a "b".png',
};
const play = { id: 'android-com.android.vending', package: 'com.android.vending', name: 'Play' };
const news = (value) => Promise.all(listeners.android.map((listener) => listener(value)));

beforeEach(async () => {
  answers['apps.list'] = [];
  answers['android.list'] = [];
  prefs.installed = [];
  await syncApps();
  calls.length = 0;
});

test('names of packages are found in both directions', () => {
  assert.equal(androidId('play'), 'com.android.vending');
  assert.equal(androidId('android-org.fdroid.fdroid'), 'org.fdroid.fdroid');
  assert.equal(shellId(storeId('tg')), 'tg');
  for (const id of ['vlc', 'wa', 'win-npp', 'waydroid', 'waydroid-window'])
    assert.equal(androidId(id), null, id);
});

test('Android apps are apps like all others, and their labels are not trusted', async () => {
  answers['android.list'] = [fdroid, play];
  await syncApps();
  assert.deepEqual(prefs.installed, [fdroid.id, 'play']);
  const app = findApp(fdroid.id);
  assert.equal(app.name, 'F-Droid img src=x onerror=alert(1)');
  assert.doesNotMatch(iconFor(fdroid.id), /"b"/);
  assert.equal(findApp('play').name, 'Play');
  assert.ok(isReal(fdroid.id) && canStart(app));

  await openApp(fdroid.id);
  assert.deepEqual(calls.at(-1), ['android.launch', 'org.fdroid.fdroid']);
  await showInPlay('tg');
  assert.deepEqual(calls.at(-1), ['android.play', 'org.telegram.messenger']);

  answers['android.remove'] = () => void (answers['android.list'] = [play]);
  await removeApp(fdroid.id);
  assert.ok(calls.some((asked) => asked.join() === 'android.remove,org.fdroid.fdroid'));
  assert.deepEqual(prefs.installed, ['play']);
});

test('windows belong to their Android app, and others have a name too', async () => {
  answers['android.list'] = [fdroid];
  await syncApps();
  assert.equal(idOfWindow({ app: 'waydroid.org.fdroid.fdroid' }), fdroid.id);
  for (const app of ['Waydroid', 'waydroid.com.android.settings']) {
    const id = idOfWindow({ app });
    assert.equal(appName(id), 'Android', app);
    assert.ok(isReal(id));
  }
});

test('nothing is promised about Android apps', async () => {
  await computerKnown;
  assert.deepEqual(rate(findApp('tg')), {
    level: '',
    label: 'Runs in the Android space',
    reason: 'first launch is slower · may be slow on this computer',
  });
  assert.equal(rate(findApp('bank')).label, 'Not supported');
  assert.equal(rate(findApp('phoneapps')).label, 'Not for this computer');
});

test('an .apk is installed by its path, and stores inside Android are noticed', async () => {
  answers['android.install'] = () => {
    answers['android.list'] = [fdroid];
    return fdroid;
  };
  const app = await installApk('Downloads/F-Droid.apk');
  assert.equal(app.id, fdroid.id);
  assert.ok(calls.some((asked) => asked.join() === 'android.install,Downloads/F-Droid.apk'));
  assert.deepEqual(prefs.installed, [fdroid.id]);

  // An app without a window of its own is installed too.
  answers['android.install'] = null;
  assert.equal(await installApk('Downloads/keyboard.apk'), null);
  answers['android.fdroid'] = () => Promise.reject(new Error('It was changed'));
  await assert.rejects(installApk(), /changed/);

  answers['android.list'] = [];
  await news({ changed: true });
  await new Promise(setImmediate);
  assert.deepEqual(prefs.installed, []);
});

test('the kind of Android is passed on, and its progress comes back', async () => {
  const seen = [];
  answers['android.setup'] = () =>
    listeners.progress.forEach((listener) => listener({ id: 'android', percent: 40 }));
  await getAndroid(true, (percent) => seen.push(percent));
  assert.deepEqual(seen, [40]);
  assert.deepEqual(calls.at(-1), ['android.setup', true]);
});
