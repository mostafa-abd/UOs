import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ownerOf, placesText, rowsOf, usesText } from '../shell/src/data/permissions.js';
import { listsText, overview, summary } from '../shell/src/data/safety.js';

test('every kind of app is known by the name that the computer uses', () => {
  assert.deepEqual(ownerOf('gimp'), ['linux', 'org.gimp.GIMP']);
  assert.deepEqual(ownerOf('web-whatsapp'), ['web', 'web-whatsapp']);
  assert.deepEqual(ownerOf('android-org.example.app'), ['android', 'org.example.app']);
  assert.deepEqual(ownerOf('win-abc'), ['windows', 'win-abc']);
  assert.equal(ownerOf('files'), null);
});

test('only what an app asked for is shown, in words', () => {
  const rows = rowsOf('linux', {
    network: true,
    files: false,
    places: ['xdg-download', 'xdg-pictures:ro', '~/Games'],
    camera: 'ask',
    notifications: 'yes',
  });
  assert.deepEqual(
    rows.map(({ right }) => right),
    ['network', 'files', 'camera'],
  );
  assert.equal(rows[1].detail, 'Downloads, Pictures (only reading), Games');
  assert.equal(rows[2].answer, 'ask');
  assert.equal(placesText([]), '');
  assert.deepEqual(
    rowsOf('web', { notifications: 'no' }).map(({ right, answer }) => [right, answer]),
    [['notifications', 'no']],
  );
});

test('the sign in the menu bar names everybody', () => {
  assert.equal(usesText([], 'camera'), '');
  assert.equal(usesText(['Brave'], 'camera'), 'Brave uses the camera');
  assert.equal(usesText(['A', 'B', 'C'], 'microphone'), 'A, B and C use the microphone');
});

const facts = {
  installed: true,
  account: { encrypted: true },
  computer: { firewall: { mode: 'on', ports: [] }, extras: { parts: [] } },
  safety: { secureBoot: true, confined: true },
  prefs: { lockAfter: '0', screenOff: '5' },
};

test('a computer with everything on is protected', () => {
  assert.deepEqual(summary(overview(facts)), ['good', 'This computer is protected']);
});

test('what is off is said, and what is still unknown is left out', () => {
  const rows = overview({
    ...facts,
    account: { encrypted: false },
    computer: {
      firewall: { mode: 'off', ports: [] },
      extras: { parts: [{ id: 'ssh', on: true }] },
    },
    safety: null,
  });
  const by = Object.fromEntries(rows.map((row) => [row.name, row.state]));
  assert.equal(by['Disk encryption'], 'warn');
  assert.equal(by.Firewall, 'warn');
  assert.equal(by.Sharing, 'plain');
  assert.equal(by['Secure Boot'], undefined);
  assert.equal(summary(rows)[1], '2 things need a look');
  const live = overview({ ...facts, installed: false, computer: null, safety: null });
  assert.deepEqual(
    live.map(({ name }) => name),
    ['Password'],
  );
});

test('a firewall whose rules are missing is not called good', () => {
  const firewall = (more) =>
    overview({ ...facts, computer: { ...facts.computer, firewall: { ports: [], ...more } } }).find(
      ({ name }) => name === 'Firewall',
    ).state;
  assert.equal(firewall({ mode: 'on', works: true }), 'good');
  assert.equal(firewall({ mode: 'on', works: false }), 'warn');
});

test('the age of the lists is said in days', () => {
  assert.equal(listsText(null), '');
  assert.equal(listsText(5), 'Its lists are from today. ');
  assert.equal(listsText(30), 'Its lists are one day old. ');
  assert.equal(listsText(80), 'Its lists are 3 days old. ');
});

test('printers that others can use are named under Sharing', () => {
  const sharing = (computer) =>
    overview({ ...facts, computer: { ...facts.computer, ...computer } }).find(
      ({ name }) => name === 'Sharing',
    ).text;
  assert.equal(sharing({}), 'Nothing is shared');
  assert.equal(sharing({ sharesPrinters: true }), 'Everybody in your network can print here');
  assert.equal(
    sharing({ sharesPrinters: true, extras: { parts: [{ id: 'folders', on: true }] } }),
    'Your network can reach folders with a password. Everybody in your network can print here',
  );
});
