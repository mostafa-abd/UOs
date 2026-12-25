import assert from 'node:assert/strict';
import { test } from 'node:test';

globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.location = { search: '' };
const { prefs } = await import('../shell/src/core/prefs.js');
const places = await import('../shell/src/data/places.js');
const { optionRows } = await import('../shell/src/shell/capture-paper.js');

test('an old setting for screenshots moves over, and nothing chosen is lost', () => {
  const old = (captureTo, savePlaces = {}) => places.fromOldSetting({ captureTo, savePlaces });
  assert.deepEqual(old('documents'), {
    captureTo: 'folder',
    savePlaces: { screenshots: 'Documents', recordings: 'Documents' },
    asks: false,
  });
  assert.deepEqual(old('pictures'), { captureTo: 'folder', savePlaces: {}, asks: false });
  // The desktop was the first setting, so nobody knows whether it was chosen. The user is asked.
  assert.deepEqual(old('desktop', { voice: 'Music' }), {
    captureTo: 'folder',
    savePlaces: { voice: 'Music' },
    asks: true,
  });
  assert.equal(old('clipboard'), null, 'stays as it is');
  assert.equal(old('folder'), null, 'was moved before');
});

test('each kind has its folder until the user chooses another one', async () => {
  assert.equal(places.placeOfKind('screenshots'), 'Pictures/Screenshots');
  assert.equal(places.markOfPath('Pictures/Screenshots'), 'area');
  assert.equal(places.markOfPath('Downloads'), null, 'a folder for everything has its own symbol');
  await places.choosePlace('screenshots', 'Desktop');
  assert.equal(places.placeOfKind('screenshots'), 'Desktop');
  assert.equal(places.markOfPath('Desktop'), null);
  await places.choosePlace('screenshots', 'Pictures/Screenshots');
  assert.deepEqual(prefs.savePlaces, {}, 'the usual folder is no choice');
  assert.equal(places.placeName('Pictures/Screenshots'), 'Pictures › Screenshots');
});

test('the tools offer the folders, and films cannot go to the clipboard', async () => {
  const chosen = (film) =>
    optionRows(film).find(([, name, isOn]) => /^(save|capture)To/.test(name) && isOn);
  assert.deepEqual(chosen(false), ['Pictures › Screenshots', 'saveTo:Pictures/Screenshots', true]);
  assert.deepEqual(chosen(true)[1], 'saveTo:Videos/Screen Recordings');
  prefs.captureTo = 'clipboard';
  assert.equal(chosen(false)[1], 'captureTo:clipboard');
  assert.equal(
    optionRows(true).some(([name]) => name === 'Clipboard'),
    false,
  );
  prefs.captureTo = 'folder';
  await places.choosePlace('recordings', 'Videos/Work');
  assert.equal(chosen(true)[0], 'Videos › Work');
});

test('icons in messages are pictures or drawings', async () => {
  globalThis.document = { documentElement: null };
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '#123456' });
  const { addressOfIcon } = await import('../shell/src/shell/paper.js');
  assert.equal(
    addressOfIcon('<img class="icon" src="data:image/png;base64,AA" alt="">', 38),
    'data:image/png;base64,AA',
  );
  const drawing = decodeURIComponent(addressOfIcon('<svg fill="var(--accent)"/>', 38));
  assert.match(drawing, /^data:image\/svg\+xml,<svg xmlns=[^>]*width="38"[^>]*fill="#123456"/);
});
