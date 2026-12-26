import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { before, test } from 'node:test';
import { makeDictionary } from '../shell/src/core/language.js';
import { kinds } from '../shell/src/data/places.js';

/** A canvas that draws nothing. */
const ink = new Proxy(
  { measureText: (text) => ({ width: String(text).length * 7 }) },
  { get: (known, key) => known[key] ?? (() => {}), set: () => true },
);

let paper;
let notices;
before(async () => {
  globalThis.document ??= {};
  Object.assign(globalThis.document, {
    body: {},
    documentElement: { dataset: {} },
    fonts: { load: async () => [] },
    createElement: () => ({ getContext: () => ink }),
  });
  Object.assign(globalThis, {
    devicePixelRatio: 1,
    getComputedStyle: () => ({ fontFamily: 'Inter', getPropertyValue: () => '#0a84ff' }),
    Path2D: class {},
    matchMedia: () => ({ matches: false, addEventListener() {} }),
  });
  paper = await import('../shell/src/shell/capture-paper.js');
  notices = await import('../shell/src/shell/notice-paper.js');
});

/** What a screen reader says must be words, and not the name of a place in the code. */
const areWords = ({ hot, names }) => {
  assert.ok(hot.length);
  for (const [, , , , , name] of hot) {
    assert.ok(names[name], `"${name}" has no name`);
    assert.match(names[name], /^[A-Z0-9]/, names[name]);
    assert.ok(!names[name].includes(':'), names[name]);
  }
};

test('every tool for pictures of the screen has a name', async () => {
  for (const mode of Object.keys(paper.modes)) {
    areWords(await paper.drawTools(mode, false));
    areWords(await paper.drawOptions(paper.modes[mode].film));
  }
});

test('the buttons of a message are called what is written on them', async () => {
  areWords(await notices.drawCount(3));
});

test('the tools, their menu and the usual folders are there in Arabic', async () => {
  const { words } = JSON.parse(await readFile('shell/languages/ar.json', 'utf8'));
  const look = makeDictionary('ar', words);
  const missing = new Set();
  for (const [mode, { film }] of Object.entries(paper.modes)) {
    const { names } = await paper.drawTools(mode, false);
    for (const name of [...Object.values(names), ...paper.optionRows(film).map(([row]) => row)])
      if (!look(name)) missing.add(name);
  }
  for (const { usual } of Object.values(kinds))
    for (const step of usual.split('/')) if (!look(step)) missing.add(step);
  assert.deepEqual([...missing], []);
});
