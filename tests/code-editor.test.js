import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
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

test('RSCode has the same name for the Store and for the system', async () => {
  const { from } = await read('store-entry.json');
  const bridge = await readFile(new URL('../system/src/code_editor.rs', import.meta.url), 'utf8');
  assert.ok(bridge.includes(`pub const APP: &str = "${from.app}";`));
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
