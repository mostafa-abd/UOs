import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, test } from 'node:test';

const { check, inside, restore, SPACES, windowsPlace } = await import('../migration/restore.mjs');

let root, folder, home;

const write = async (path, text) => {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, text);
};
const read = (path) => readFile(path, 'utf8');

/** A small copy as Copy-Programs.ps1 writes it: one Linux program and one that needs Wine. */
const files = {
  'telegram/1/key_datas': 'account',
  'telegram/1/chats/one': 'hello',
  'git/1/.gitconfig': '[user]',
  'notes-app/1/session.xml': 'open files',
  'notes-app/2/notes.exe': 'program',
  'notes-app/registry-1.reg': 'keys',
};
const user = 'C:\\Users\\Old Name';
const programs = [
  {
    id: 'telegram',
    name: 'Telegram Desktop',
    way: 'linux',
    signIn: 'kept',
    parts: [
      {
        kind: 'data',
        what: 'Account and chats',
        path: 'telegram/1',
        windowsPath: `${user}\\AppData\\Roaming\\Telegram Desktop\\tdata`,
        to: '~/.local/share/TelegramDesktop/tdata',
      },
    ],
  },
  {
    id: 'git',
    name: 'Git',
    way: 'linux',
    signIn: 'unknown',
    parts: [
      {
        kind: 'data',
        what: 'Settings',
        path: 'git/1',
        windowsPath: `${user}\\.gitconfig`,
        to: '~/.gitconfig',
        file: true,
      },
    ],
  },
  {
    id: 'notes-app',
    name: 'Notes App',
    way: 'unknown',
    signIn: 'unknown',
    parts: [
      {
        kind: 'data',
        what: 'Data',
        path: 'notes-app/1',
        windowsPath: `${user}\\AppData\\Roaming\\Notes App`,
        to: null,
      },
      {
        kind: 'program',
        what: 'Program',
        path: 'notes-app/2',
        windowsPath: 'D:\\Tools\\Notes App',
        to: null,
      },
      { kind: 'registry', what: 'Registry', path: 'notes-app/registry-1.reg', to: null },
    ],
  },
];

const save = (list = programs) =>
  writeFile(
    join(folder, 'bundle.json'),
    JSON.stringify({ format: 1, windowsUser: 'Old Name', programs: list }),
  );

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), 'uos-restore-'));
  folder = join(root, 'copy');
  home = join(root, 'home');
  const sums = [];
  for (const [name, text] of Object.entries(files)) {
    await write(join(folder, name), text);
    sums.push(`${createHash('sha256').update(text).digest('hex')}  ${name}\n`);
  }
  await writeFile(join(folder, 'files.sha256'), sums.join(''));
  await save();
});
afterEach(() => rm(root, { recursive: true, force: true }));

test('data of a program lands where its Linux version looks for it', async () => {
  await restore(folder, { home });
  assert.equal(await read(join(home, '.local/share/TelegramDesktop/tdata/chats/one')), 'hello');
  assert.equal(await read(join(home, '.gitconfig')), '[user]');
});

test('another program keeps its folders, data and registry in a space of its own', async () => {
  await restore(folder, { home, only: ['notes-app'] });
  const space = join(home, SPACES, 'notes-app');
  const data = 'drive_c/users/Old Name/AppData/Roaming/Notes App/session.xml';
  assert.equal(await read(join(space, data)), 'open files');
  assert.equal(await read(join(space, 'drive_d/Tools/Notes App/notes.exe')), 'program');
  const note = JSON.parse(await read(join(space, 'space.json')));
  assert.deepEqual(note.registry, ['registry/registry-1.reg']);
  assert.equal(await read(join(space, note.registry[0])), 'keys');
  await assert.rejects(read(join(home, '.gitconfig')));
});

test('what is already there is moved aside, and only once', async () => {
  await write(join(home, '.gitconfig'), 'mine');
  const [result] = await restore(folder, { home, only: ['git'] });
  assert.equal(await read(join(home, '.gitconfig')), '[user]');
  assert.equal(await read(result.placed[0].aside), 'mine');
  await assert.rejects(restore(folder, { home, only: ['git'] }), /still there/);
  assert.equal(await read(join(home, '.gitconfig')), '[user]');
});

test('a damaged copy is refused before anything is written', async () => {
  await writeFile(join(folder, 'telegram/1/key_datas'), 'other');
  await rm(join(folder, 'git/1/.gitconfig'));
  await writeFile(join(folder, 'extra.txt'), 'new');
  const { problems } = await check(folder);
  assert.deepEqual(problems.sort(), [
    'changed: telegram/1/key_datas',
    'missing: git/1/.gitconfig',
    'not in the list: extra.txt',
  ]);
  await assert.rejects(restore(folder, { home }), /damaged/);
  await assert.rejects(read(join(home, '.local/share/TelegramDesktop/tdata/chats/one')));
});

test('names from the other computer cannot lead out of their folder', async () => {
  for (const path of ['../x', '/etc/passwd', '.', '', 'a/../../x'])
    assert.throws(() => inside(home, path), /safe path/, path);
  for (const path of ['C:\\a\\..\\..\\b', '\\\\server\\x', 'C:', 'x\\y'])
    assert.throws(() => windowsPlace(path), /full Windows path/, path);
  const [telegram] = structuredClone(programs);
  telegram.parts[0].to = '~/../other/.ssh';
  await save([telegram]);
  await assert.rejects(restore(folder, { home }), /safe path/);
  await save([{ ...telegram, id: '../../x' }]);
  await assert.rejects(restore(folder, { home }), /safe name/);
});
