/**
 * Makes the source of our code editor: RSCode at the commit in ../product.json, our patches on top,
 * our name and icon.
 *
 *   node apps/code/build/prepare.mjs <empty folder>
 *   node apps/code/build/prepare.mjs <empty folder> --only product-name   for a comparison
 *
 * Each patch becomes a commit in the folder, so patches.mjs can write them back.
 */
/* global console, URL */
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const HERE = fileURLToPath(new URL('..', import.meta.url));
const PATCHES = join(HERE, 'patches');

/** What a patch says about itself: the text in front of the first change. */
export function headerOf(patch) {
  const at = patch.search(/^diff --git /m);
  const text = patch.slice(0, at < 0 ? patch.length : at).trim();
  const [title, ...rest] = text.split('\n');
  return { title, text: rest.join('\n').trim() };
}

/** Our values for the product.json of RSCode, with our defaults for its settings. */
export const productOf = (
  { name, id, command, dataFolder, release, basedOn, settings: own },
  settings,
) => ({
  nameShort: name,
  nameLong: name,
  applicationName: command,
  dataFolderName: dataFolder,
  darwinBundleIdentifier: id,
  linuxDesktopName: id,
  linuxIconName: command,
  flatpakId: id,
  urlProtocol: command,
  release,
  basedOn,
  settingsFrom: '.rscode',
  configurationDefaults: { ...settings, ...own },
  // New versions come with the Store of the system.
  updateUrl: null,
  downloadUrl: null,
  releaseNotesUrl: null,
});

/** The part of NOTICE.txt that the license asks for: that the files were changed, and how. */
export function noticeOf({ name, source }, patches) {
  const list = patches.map(({ title, text }) => {
    const what = /What: ([\s\S]*?)(?=\n[A-Z][a-z]+: |$)/.exec(text)?.[1].replace(/\s+/g, ' ');
    return `- ${title}.${what ? ` ${what}` : ''}`;
  });
  return `${name}

${name} is a changed version of RSCode (${source.rscode.repository}, commit ${source.rscode.commit}).
It is not made or supported by the makers of RSCode. It is under the same license, the Apache License, Version 2.0
(LICENSE.txt). These are the changes; each changed file says that it was changed.

${list.join('\n')}

The notices of RSCode follow.

`;
}

const COMMENT = { rs: '//', ts: '//', js: '//', mjs: '//', toml: '#', wgsl: '//' };

/** Puts "changed" into the first line of a file, or into the second after "#!". */
export function markChanged(file, text, name) {
  const script = text.startsWith('#!');
  const kind = file.slice(file.lastIndexOf('.') + 1);
  const comment = COMMENT[kind] ?? (script ? (/^#!.*\bbun\b/.test(text) ? '//' : '#') : null);
  if (!comment) return text;
  const line = `${comment} Changed for ${name}: see NOTICE.txt.\n`;
  const at = script ? text.indexOf('\n') + 1 : 0;
  return text.slice(0, at) + line + text.slice(at);
}

function main() {
  const [folder, option, names] = process.argv.slice(2);
  if (!folder) throw new Error('Say into which folder');
  const only = option === '--only' ? names.split(',') : null;
  const root = resolve(folder);
  const product = JSON.parse(readFileSync(join(HERE, 'product.json'), 'utf8'));
  const { rscode, gpui, extensions } = product.source;
  const git = (...args) =>
    execFileSync('git', ['-C', root, ...args], { stdio: ['pipe', 'pipe', 'inherit'] });
  const commit = (title) => {
    git('add', '-A');
    git('-c', 'user.name=build', '-c', 'user.email=build@localhost', 'commit', '-qm', title);
  };
  /** A commit is named by the hash of all it holds, so nothing else can come in its place. */
  const load = (into, { repository, commit: hash }) => {
    mkdirSync(into, { recursive: true });
    const run = (...args) => execFileSync('git', ['-C', into, ...args], { stdio: 'inherit' });
    run('init', '-q');
    run('config', 'core.autocrlf', 'false');
    run('fetch', '-q', '--depth', '1', repository, hash);
    run('checkout', '-q', 'FETCH_HEAD');
  };

  load(root, rscode);
  const crates = join(root, '.git', 'gpui-fast');
  load(crates, gpui);
  for (const crate of gpui.crates)
    cpSync(join(crates, 'crates', crate), join(root, 'native/vendor/gpui-fast/crates', crate), {
      recursive: true,
    });
  rmSync(crates, { recursive: true, force: true });
  commit(`Add ${gpui.crates.join(', ')} of gpui-fast ${gpui.commit}, unchanged`);
  const base = `${git('rev-parse', 'HEAD')}`.trim();

  const patches = [];
  for (const file of readdirSync(PATCHES).sort()) {
    const name = /^\d+-(.+)\.patch$/.exec(file)?.[1];
    if (!name || (only && !only.includes(name))) continue;
    const text = readFileSync(join(PATCHES, file), 'utf8');
    console.log(file);
    git('apply', '--whitespace=nowarn', join(PATCHES, file));
    const header = headerOf(text);
    patches.push(header);
    commit(`${header.title}\n\n${header.text}\n\nPatch: ${name}`);
  }

  const theirs = join(root, 'port/product.json');
  const settings = JSON.parse(readFileSync(join(HERE, 'settings.json'), 'utf8'));
  const values = { ...JSON.parse(readFileSync(theirs, 'utf8')), ...productOf(product, settings) };
  for (const extension of values.portBuiltInExtensions) {
    extension.sha256 = extensions[extension.name];
    if (!extension.sha256) throw new Error(`No hash for ${extension.name}`);
  }
  writeFileSync(theirs, `${JSON.stringify(values, null, '\t')}\n`);
  const icon = [
    '-w',
    '512',
    '-h',
    '512',
    join(HERE, 'icon.svg'),
    '-o',
    join(root, 'port/AppIcon.png'),
  ];
  execFileSync('rsvg-convert', icon, { stdio: 'inherit' });
  const letterpress = 'native/crates/app/src/workbench/letterpress.svg';
  cpSync(join(HERE, 'letterpress.svg'), join(root, letterpress));
  const notice = join(root, 'NOTICE.txt');
  writeFileSync(notice, noticeOf(product, patches) + readFileSync(notice, 'utf8'));
  for (const file of `${git('diff', '--name-only', '--diff-filter=AM', base, 'HEAD')}`
    .split('\n')
    .filter(Boolean)) {
    const path = join(root, file);
    writeFileSync(path, markChanged(file, readFileSync(path, 'utf8'), product.name));
  }
  commit(`Call it ${product.name}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
