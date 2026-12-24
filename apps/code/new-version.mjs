/**
 * Puts the newest release of RSCode into store-entry.json. It loads the file once to count its
 * bytes and its SHA-256, and keeps nothing.
 *
 *   node apps/code/new-version.mjs            writes the new version
 *   node apps/code/new-version.mjs --check    only says whether there is one
 *
 * Install the new version and work with it before you publish it: docs/code-editor.md.
 */
/* global console, fetch, URL */
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { format } from 'prettier';

const ENTRY = new URL('store-entry.json', import.meta.url);
const NEWEST = 'https://api.github.com/repos/rokartur/rscode/releases/latest';

/** What the entry needs from a release: { version, url, size, sha256 }. */
export function flatpakOf(release) {
  const version = release.tag_name.replace(/^v/, '');
  const file = release.assets.find(({ name }) => name === `RSCode-${version}-linux-x64.flatpak`);
  if (!file) throw new Error(`Release ${release.tag_name} has no Flatpak for these computers`);
  const sha256 = file.digest?.replace(/^sha256:/, '');
  return { version, url: file.browser_download_url, size: file.size, sha256 };
}

/** Loads the file and compares it with what the release says about it. */
async function weigh({ url, size, sha256 }) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  const hash = createHash('sha256');
  let bytes = 0;
  for await (const part of answer.body) {
    hash.update(part);
    bytes += part.length;
  }
  const own = hash.digest('hex');
  if (bytes !== size || (sha256 && own !== sha256))
    throw new Error('The file is not the one that the release describes');
  return { size: bytes, sha256: own };
}

async function main() {
  const entry = JSON.parse(await readFile(ENTRY, 'utf8'));
  const answer = await fetch(NEWEST, { headers: { accept: 'application/vnd.github+json' } });
  if (!answer.ok) throw new Error(`${NEWEST}: ${answer.status}`);
  const found = flatpakOf(await answer.json());
  if (found.version === entry.from.version) return console.log(`${found.version} is the newest`);
  console.log(`${entry.from.version} → ${found.version}`);
  if (process.argv.includes('--check')) return;
  Object.assign(entry.from, { version: found.version, url: found.url }, await weigh(found));
  // Icon and pictures come from the same release.
  const text = JSON.stringify(entry).replace(
    /(raw\.githubusercontent\.com\/rokartur\/rscode\/)v[^/"]+/g,
    `$1v${found.version}`,
  );
  await writeFile(ENTRY, await format(text, { parser: 'json', printWidth: 100 }));
  console.log(`Written to ${fileURLToPath(ENTRY)}. Try it now, and look at "installed" too.`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main();
