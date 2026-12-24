/**
 * Writes the patches from a folder made by prepare.mjs. Change a commit there or add one; its message
 * says "What:", "Why:" and "From:" and ends with "Patch: <name>".
 *
 *   node apps/code/build/patches.mjs <folder>
 */
/* global console, URL */
import { execFileSync } from 'node:child_process';
import { readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const PATCHES = fileURLToPath(new URL('../patches', import.meta.url));
const git = (...args) =>
  execFileSync('git', ['-C', process.argv[2], ...args], {
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  });

for (const file of readdirSync(PATCHES)) if (file.endsWith('.patch')) rmSync(join(PATCHES, file));
const marked = ['--grep=^Patch: ', '--reverse', '--format=%H', 'HEAD'];
let count = 0;
for (const hash of git('log', ...marked)
  .split('\n')
  .filter(Boolean)) {
  const message = git('show', '-s', '--format=%B', hash);
  const name = /^Patch: (.+)$/m.exec(message)[1];
  const file = `${String(++count).padStart(3, '0')}-${name}.patch`;
  const changes = git('show', '--format=', '--full-index', '--binary', '--no-renames', hash);
  const header = message.replace(/\n*^Patch: .+$\n*/m, '\n');
  writeFileSync(join(PATCHES, file), `${header.trim()}\n\n${changes}`);
  console.log(file);
}
