import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import test from 'node:test';
import { headerOf, markChanged, noticeOf, productOf } from '../apps/code/build/prepare.mjs';

const read = async (name) =>
  JSON.parse(await readFile(new URL(`../apps/code/${name}`, import.meta.url), 'utf8'));

test('the Store offers one exact file of our build', async () => {
  const { from, icon, name } = await read('store-entry.json');
  const product = await read('product.json');
  assert.deepEqual([name, from.app], [product.name, product.id]);
  assert.ok(from.version.endsWith(`.${product.release}`));
  const release = `https://github.com/mostafa-abd/universal-os/releases/download/ucode-${from.version}/`;
  assert.equal(from.url, `${release}ucode-${from.version}-linux-x64.flatpak`);
  assert.match(from.sha256, /^[0-9a-f]{64}$/);
  assert.ok(icon.endsWith('/universal-os/main/apps/code/icon.svg'));
});

test('the system knows both editors by their names', async () => {
  const { id, dataFolder } = await read('product.json');
  const bridge = await readFile(new URL('../system/src/code_editor.rs', import.meta.url), 'utf8');
  assert.ok(bridge.includes('const RSCODE: &str = "io.github.rokartur.rscode";'));
  assert.ok(bridge.includes(`const UCODE: &str = "${id}";`));
  assert.ok(bridge.includes(`(UCODE, "${dataFolder}")`));
});

test('every patch says what it does, why, and where it comes from', async () => {
  const folder = new URL('../apps/code/patches/', import.meta.url);
  const files = await readdir(folder);
  assert.ok(files.length > 0);
  for (const file of files) {
    assert.match(file, /^\d{3}-[a-z-]+\.patch$/);
    const { title, text } = headerOf(await readFile(new URL(file, folder), 'utf8'));
    assert.ok(title.length > 10 && title.length <= 100, `${file}: ${title}`);
    for (const part of ['What: ', 'Why: ', 'From: '])
      assert.ok(text.includes(part), `${file} has no "${part}"`);
  }
});

test('the changed editor has its own name, and starts with our settings', async () => {
  const [product, settings] = [await read('product.json'), await read('settings.json')];
  const values = productOf(product, settings);
  assert.equal(values.nameLong, product.name);
  assert.equal(values.flatpakId, product.id);
  assert.equal(values.configurationDefaults['telemetry.telemetryLevel'], 'off');
  // Its own settings come over those that both editors share.
  assert.equal(values.configurationDefaults['editor.cursorBlinking'], 'blink');
  // The license gives no right to the name of the original, only the notice names it.
  const { basedOn, settingsFrom, ...rest } = values;
  assert.match(basedOn, /RSCode by Artur Rok/);
  assert.equal(settingsFrom, '.rscode');
  assert.doesNotMatch(JSON.stringify(rest), /rscode/i);
});

test('the notice lists the changes, and changed files say that they are', async () => {
  const product = await read('product.json');
  const patch =
    'A title\n\nWhat: one thing\nand more.\nWhy: so.\nFrom: own.\n\ndiff --git a/x b/x\n+What: no\n';
  const header = headerOf(patch);
  assert.deepEqual(header, {
    title: 'A title',
    text: 'What: one thing\nand more.\nWhy: so.\nFrom: own.',
  });
  const notice = noticeOf(product, [header]);
  assert.ok(notice.includes('- A title. one thing and more.\n'));
  assert.ok(notice.includes(product.source.rscode.commit));
  assert.equal(
    markChanged('a.rs', 'fn a() {}\n', 'X'),
    '// Changed for X: see NOTICE.txt.\nfn a() {}\n',
  );
  assert.equal(
    markChanged('run', '#!/bin/bash\nls\n', 'X'),
    '#!/bin/bash\n# Changed for X: see NOTICE.txt.\nls\n',
  );
  assert.equal(markChanged('a.json', '{}', 'X'), '{}');
});
