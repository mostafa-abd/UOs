import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import test from 'node:test';
import { headerOf, markChanged, noticeOf, productOf } from '../apps/code/build/prepare.mjs';
import { flatpakOf } from '../apps/code/new-version.mjs';

const read = async (name) =>
  JSON.parse(await readFile(new URL(`../apps/code/${name}`, import.meta.url), 'utf8'));

test('the Store offers one exact file of RSCode', async () => {
  const { from, icon, screenshots } = await read('store-entry.json');
  const release = `https://github.com/rokartur/rscode/releases/download/v${from.version}/`;
  assert.equal(from.url, `${release}RSCode-${from.version}-linux-x64.flatpak`);
  assert.match(from.sha256, /^[0-9a-f]{64}$/);
  for (const picture of [icon, ...screenshots])
    assert.ok(picture.includes(`/rokartur/rscode/v${from.version}/`), picture);
});

test('the system knows both editors by the names of the Store and of the build', async () => {
  const { from } = await read('store-entry.json');
  const { id, dataFolder } = await read('product.json');
  const bridge = await readFile(new URL('../system/src/code_editor.rs', import.meta.url), 'utf8');
  assert.ok(bridge.includes(`const RSCODE: &str = "${from.app}";`));
  assert.ok(bridge.includes(`const UCODE: &str = "${id}";`));
  assert.ok(bridge.includes(`(UCODE, "${dataFolder}")`));
});

test('the entry of our build only waits for its file', async () => {
  const { from, icon, name } = await read('store-entry.next.json');
  const product = await read('product.json');
  assert.deepEqual([name, from.app], [product.name, product.id]);
  assert.ok(from.version.endsWith(`.${product.release}`));
  const official = (await read('store-entry.json')).from;
  const missing = Object.keys(official).filter((key) => !(key in from));
  assert.deepEqual(missing, ['url', 'sha256', 'size']);
  assert.ok(icon.endsWith('/universal-os/main/apps/code/icon.svg'));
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

test('finds the Flatpak in a release', () => {
  const file = (name, digest) => ({
    name,
    size: 5,
    digest,
    browser_download_url: `https://${name}`,
  });
  const release = {
    tag_name: 'v2.0.1',
    assets: [
      file('RSCode-2.0.1-linux-arm64.flatpak', 'sha256:a'),
      file('RSCode-2.0.1-linux-x64.deb', 'sha256:b'),
      file('RSCode-2.0.1-linux-x64.flatpak', 'sha256:c'),
    ],
  };
  assert.deepEqual(flatpakOf(release), {
    version: '2.0.1',
    url: 'https://RSCode-2.0.1-linux-x64.flatpak',
    size: 5,
    sha256: 'c',
  });
  assert.throws(() => flatpakOf({ tag_name: 'v3', assets: [] }), /no Flatpak/);
});
