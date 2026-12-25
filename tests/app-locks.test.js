import assert from 'node:assert/strict';
import { test } from 'node:test';

/** The answers of the bridge, which every test changes. */
const does = { status: () => null };
globalThis.host = {
  system: true,
  call: async (name, ...args) => does[name](...args),
  on: () => {},
};
const locks = await import('../shell/src/data/app-locks.js');

const gimp = 'linux-org.gimp.GIMP';
const know = (apps, again = 'close') => locks.setAppLocks({ set: true, again, apps });

test('nothing private is shown before the computer has said what is locked', () => {
  assert.equal(locks.locksAreKnown(), false);
  let told = 0;
  locks.onAppLocksChange(() => told++);
  locks.setAppLocks({ set: false, again: 'close', apps: [] });
  assert.equal(locks.locksAreKnown(), true);
  // It is the same as at the start, but what waits for it has to be drawn.
  assert.equal(told, 1);
  locks.setAppLocks({ set: false, again: 'close', apps: [] });
  assert.equal(told, 1);
});

test('without a password nothing is locked and nothing is hidden', () => {
  assert.equal(locks.hasAppLock('notes'), false);
  assert.equal(locks.isAppLocked('notes'), false);
  assert.deepEqual(locks.unlockedApps(), []);
  const notice = { app: 'notes', appName: 'Notes', title: 'Buy milk', text: 'and bread' };
  assert.equal(locks.veiled(notice), notice);
});

test('an app is found by the name that the shell gives it', () => {
  know([
    { id: gimp, open: false, data: 'locked' },
    { id: 'notes', open: true, data: null },
  ]);
  assert.equal(locks.isAppLocked('gimp'), true);
  assert.equal(locks.hasAppLock('notes'), true);
  assert.equal(locks.isAppLocked('notes'), false);
  assert.deepEqual(locks.unlockedApps(), ['notes']);
});

test('a notification of a locked app says nothing of its text', () => {
  know([{ id: 'mail', open: false, data: null }]);
  const secret = {
    app: 'mail',
    appName: 'Mail',
    title: 'From the bank',
    text: 'Your code is 1234',
    actions: [['Copy 1234', 'copy']],
    dots: { color: 'red' },
  };
  const shown = JSON.stringify(locks.veiled(secret));
  assert.doesNotMatch(shown, /bank|1234|red/);
  assert.match(shown, /Mail/);
  // The notice itself is whole again when the app is open.
  know([{ id: 'mail', open: true, data: null }]);
  assert.equal(locks.veiled(secret).text, 'Your code is 1234');
});

test('the way to take a password away cannot be locked', () => {
  for (const id of ['files', 'settings', 'apps', 'about', 'setup', ''])
    assert.equal(locks.canLockApp(id), false, id);
  for (const id of ['notes', 'browser', 'gimp', 'web-whatsapp'])
    assert.equal(locks.canLockApp(id), true, id);
});

test('only the data of an app from Flathub is promised to be encrypted', () => {
  assert.equal(locks.canEncryptApp('linux-org.x.Y'), true);
  for (const id of ['notes', 'web-whatsapp', 'win-npp', 'android-org.x'])
    assert.equal(locks.canEncryptApp(id), false, id);
  assert.equal(locks.canEncryptApp('linux-com.visualstudio.code'), false);
  know([
    { id: 'linux-org.x.Y', open: false, data: 'locked' },
    { id: 'notes', open: false, data: null },
  ]);
  assert.match(locks.protectionOf('linux-org.x.Y'), /data is encrypted/);
  assert.match(locks.protectionOf('notes'), /not encrypted/);
});

test('the minutes away are only counted when they were chosen', () => {
  for (const [again, minutes] of [
    ['close', null],
    ['lock', null],
    ['5', 5],
    ['15', 15],
  ]) {
    know([], again);
    assert.equal(locks.awayMinutes(), minutes, again);
  }
});

test('when the bridge does not answer, what was locked stays locked', async () => {
  know([{ id: 'notes', open: false, data: null }]);
  does['applock.list'] = () => {
    throw new Error('Not now');
  };
  await locks.loadAppLocks();
  assert.equal(locks.isAppLocked('notes'), true);
});
