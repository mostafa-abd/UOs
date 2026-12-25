/** Office on Universal OS itself, with a computer that only pretends. Runs in a process of its own. */
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

const calls = [];
const answers = { about: { memoryKb: 7_900_000 }, 'apps.list': [] };
globalThis.host = {
  system: true,
  on: () => {},
  call: async (name, ...args) => {
    calls.push([name, ...args]);
    if (answers[name] instanceof Error) throw answers[name];
    return answers[name] ?? null;
  },
};

const {
  dayOf,
  documentsOf,
  folderOf,
  isOfficeApp,
  office,
  officeApps,
  online,
  openDocument,
  others,
  readOffice,
} = await import('../shell/src/data/office.js');
const { endApp, isReal, openApp } = await import('../shell/src/data/real-apps.js');
const { idOfWindow } = await import('../shell/src/data/window-owner.js');
const { systemApps } = await import('../shell/src/data/system-apps.js');
const { appOf } = await import('../shell/src/data/activity.js');
const { webApps, webId } = await import('../stores/web-apps.js');

test('the four programs have windows of their own', async () => {
  for (const id of Object.keys(officeApps)) {
    assert.ok(systemApps[id].name && isOfficeApp(id) && isReal(id), id);
    assert.equal(idOfWindow({ app: `universal-os-${id}` }), id);
    assert.equal(appOf(id), id);
  }
  // Office itself is a part of the shell.
  assert.ok(systemApps.office && !isOfficeApp('office') && !isReal('office'));
  calls.length = 0;
  await openApp('writer');
  await endApp('slides');
  await openDocument('tables', 'Documents/a:b.xlsx');
  await openDocument('pdf');
  assert.deepEqual(calls, [
    ['apps.launch', 'writer'],
    ['apps.end', 'slides'],
    ['office.open', 'tables', 'Documents/a:b.xlsx'],
    ['office.open', 'pdf'],
  ]);
});

test('Office shows what is there, and says why when it cannot', async () => {
  const letter = { name: 'a.docx', path: 'Documents/a.docx', app: 'writer', modified: 1 };
  const plan = { name: 'b.xlsx', path: 'b.xlsx', app: 'tables', modified: 2 };
  answers['office.status'] = { apps: ['writer'], version: '1' };
  answers['office.recent'] = [plan, letter];
  assert.equal(await readOffice(), true);
  assert.equal(await readOffice(), false, 'nothing is drawn again without a change');
  assert.deepEqual(office.apps, ['writer']);
  assert.deepEqual(documentsOf('home'), [plan, letter]);
  assert.deepEqual(documentsOf('writer'), [letter]);
  answers['office.recent'] = new Error('The disk cannot be read');
  await readOffice();
  assert.equal(office.problem, 'The disk cannot be read');
  assert.deepEqual(office.apps, ['writer'], 'what was known stays');
});

test('folders and days are written for people', () => {
  assert.equal(folderOf('Documents/Money/b.xlsx'), 'Documents › Money');
  assert.equal(folderOf('b.xlsx'), 'Home');
  const now = new Date(2026, 11, 24, 10).getTime();
  assert.equal(dayOf(new Date(2026, 11, 24, 1).getTime(), now), 'Today');
  assert.equal(dayOf(new Date(2026, 11, 23, 1).getTime(), now), 'Yesterday');
  assert.equal(dayOf(new Date(2026, 5, 2).getTime(), now), 'June 2');
  assert.equal(dayOf(new Date(2025, 5, 2).getTime(), now), 'June 2, 2025');
});

test('every web app of Office is one that the shell can open', () => {
  const known = new Set(webApps.map(([name]) => webId(name)));
  for (const id of online.flatMap(({ apps }) => Object.keys(apps))) assert.ok(known.has(id), id);
  for (const { id, text } of others) assert.ok(id && text, id);
});

test('every place in the sidebar has a picture that exists', async () => {
  const { symbols } = await import('../shell/src/art/symbols.js');
  const { readFile } = await import('node:fs/promises');
  const code = await readFile(new URL('../shell/src/apps/office.js', import.meta.url), 'utf8');
  const icons = [...code.matchAll(/icon: '(\w+)'/g)].map(([, name]) => name);
  assert.ok(icons.length >= 3);
  for (const name of icons) assert.ok(symbols[name], name);
});
