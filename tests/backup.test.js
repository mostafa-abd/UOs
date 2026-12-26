import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  describeBackup,
  describeUnread,
  goodDisks,
  nameOfBackup,
  problemWithPassword,
} from '../shell/src/data/backup.js';
import {
  nameForSettings,
  readSettingsFile,
  writeSettingsFile,
} from '../shell/src/data/settings-file.js';

const now = new Date(2026, 11, 25, 15, 0).getTime();
const at = (...parts) => new Date(...parts).getTime() / 1000;
const last = at(2026, 11, 25, 14, 0);

test('the backup says how it is', () => {
  assert.match(describeUnread({ count: 2, first: ['Documents/a', 'b'] }), /“Documents\/a”$/);
  assert.equal(describeBackup({ on: false }).text, 'There is no backup yet');
  const good = { on: true, there: true, name: 'Blue disk', last, size: 5e9 };
  assert.deepEqual(describeBackup(good, now), {
    text: 'Last backup: Today, 2:00 PM',
    detail: 'On “Blue disk” · 5.0 GB',
  });
  assert.match(
    describeBackup({ ...good, there: false }, now).detail,
    /when the disk is connected again/,
  );
  const away = describeBackup({ ...good, there: false, server: true }, now);
  assert.match(away.detail, /when the server responds/);
  assert.deepEqual(describeBackup({ ...good, problem: 'The backup disk is full' }, now), {
    text: 'The last backup failed',
    detail: 'The backup disk is full. The previous one is from Today, 2:00 PM',
  });
  assert.equal(describeBackup({ ...good, last: null }).text, 'The first backup starts soon');
  assert.equal(describeBackup({ ...good, running: { step: 'copy' } }).text, 'Copying new items…');
});

test('only disks that can be written hold a backup', () => {
  const disk = { state: 'ready', disc: false, readOnly: false };
  assert.equal(
    goodDisks([
      disk,
      { ...disk, readOnly: true },
      { ...disk, disc: true },
      { ...disk, state: 'locked' },
      { ...disk, phone: true },
      { ...disk, server: 'webdav' },
      { ...disk, inside: true },
    ]).length,
    1,
  );
  assert.equal(goodDisks([{ ...disk, server: 'smb' }]).length, 1);
  assert.equal(
    nameOfBackup({ user: 'mona', computer: 'laptop', last }, now),
    'mona on laptop, Today',
  );
});

test('a password is long enough and typed twice, or there is none', () => {
  assert.equal(problemWithPassword('', ''), '');
  assert.equal(problemWithPassword('long enough', 'long enough'), '');
  assert.match(problemWithPassword('short', 'short'), /8 characters/);
  assert.match(problemWithPassword('long enough', 'other'), /not the same/);
  assert.match(problemWithPassword('', 'other'), /not the same/);
});

const parts = {
  settings: {
    format: 1,
    data: { theme: 'dark', accent: 'blue"><img src=x onerror=alert(1)>', dockSize: 60 },
  },
  notes: { format: 1, data: { notes: [{ id: 1, text: '<b>Mine</b>' }] } },
  other: { format: 1, data: { x: 1 } },
};

test('settings go into a file and come back', () => {
  const file = readSettingsFile(writeSettingsFile(parts, 'data:image/jpeg;base64,AAAA'));
  assert.deepEqual(
    file.parts.settings.data,
    { theme: 'dark', dockSize: 60 },
    'markup is no choice',
  );
  assert.equal(file.parts.notes.data.notes[0].text, '<b>Mine</b>', 'a note can hold anything');
  assert.equal(file.parts.other, undefined);
  assert.equal(file.wallpaper, 'data:image/jpeg;base64,AAAA');
  assert.equal(readSettingsFile(writeSettingsFile(parts, 'A'.repeat(2e6))).wallpaper, null);
  assert.match(nameForSettings(new Date(2026, 11, 25)), /^Settings, Dec 25 2026\.uos-settings$/);
});

test('a file that is something else is refused', () => {
  for (const text of [
    '',
    '{}',
    '[]',
    'null',
    '{"what":"universal-os-settings"}',
    '{"what":"universal-os-settings","parts":{"notes":{"data":{}}}}',
  ])
    assert.throws(() => readSettingsFile(text), /settings/);
});
