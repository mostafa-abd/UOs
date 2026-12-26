/** Scripts of the image that are not written in the language of this folder. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { test } from 'node:test';

const python = ['python3', 'python'].find(
  (name) => spawnSync(name, ['-c', 'import sqlite3']).status === 0,
);
const catalogue = 'image/config/includes.chroot/usr/libexec/universal-os/windows-catalogue';

test('a list of programs from the future is loaded anew', { skip: !python }, () => {
  const steps = `
import importlib.machinery, importlib.util, os, pathlib, sys, tempfile, time
sys.dont_write_bytecode = True
loader = importlib.machinery.SourceFileLoader('catalogue', sys.argv[1])
part = importlib.util.module_from_spec(importlib.util.spec_from_loader('catalogue', loader))
loader.exec_module(part)
asked = []
def ask(address, *rest):
    asked.append(address)
    raise OSError('no network in a test')
part.ask = ask
with tempfile.TemporaryDirectory() as folder:
    part.CACHE = pathlib.Path(folder)
    place = part.CACHE / 'winget.db'
    place.write_text('')
    for age in (60, 2 * part.DAY, -5 * part.DAY):
        os.utime(place, (time.time() - age,) * 2)
        asked.clear()
        assert part.newest_list() == place
        print(len(asked))
`;
  const { stdout, stderr } = spawnSync(python, ['-c', steps, catalogue], { encoding: 'utf8' });
  assert.deepEqual(stdout.split(/\s+/).filter(Boolean), ['0', '1', '1'], stderr);
});

test('no workflow takes what another run has built', async () => {
  const folder = '.github/workflows/';
  for (const name of await readdir(folder)) {
    const text = await readFile(folder + name, 'utf8');
    assert.doesNotMatch(text, /gh run download|run-id:/, name);
  }
});
