/**
 * Puts programs and their data, copied by windows/Copy-Programs.ps1, in place on Universal OS.
 *
 *   node migration/restore.mjs <folder> --check          only compares every file with its checksum
 *   node migration/restore.mjs <folder> [--only telegram,vlc] [--home /home/you]
 *
 * Data of a program with a Linux version goes where that version looks for it. Every other program
 * gets a Windows space of its own, with the same folders it had, ready for Wine. What is already
 * there is moved aside, never overwritten.
 */
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { chmod, cp, lstat, mkdir, readFile, readdir, rename, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { dirname, join, posix, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

export const SPACES = '.local/share/universal-os/windows';
const ASIDE = '.before-move';

const exists = (path) =>
  lstat(path).then(
    () => true,
    () => false,
  );

/** The folder comes from another computer, so no name in it may lead out of where it belongs. */
export function inside(root, relative) {
  const path = resolve(root, relative);
  if (path === resolve(root) || !path.startsWith(resolve(root) + sep))
    throw new Error(`Not a safe path: ${relative}`);
  return path;
}

async function hash(path) {
  const sum = createHash('sha256');
  for await (const chunk of createReadStream(path)) sum.update(chunk);
  return sum.digest('hex');
}

async function listFiles(root, folder = '') {
  const entries = await readdir(join(root, folder), { withFileTypes: true });
  const lists = await Promise.all(
    entries.map((entry) => {
      const name = posix.join(folder, entry.name);
      if (entry.isSymbolicLink()) throw new Error(`There is a link in the folder: ${name}`);
      return entry.isDirectory() ? listFiles(root, name) : [name];
    }),
  );
  return lists.flat();
}

/** Compares every file with its checksum. Returns what is missing, changed or was never listed. */
export async function check(folder) {
  const text = await readFile(join(folder, 'files.sha256'), 'utf8');
  const sums = new Map(
    text
      .split('\n')
      .filter(Boolean)
      .map((line) => [line.slice(66), line.slice(0, 64)]),
  );
  const problems = [];
  for (const [name, sum] of sums) {
    const path = inside(folder, name);
    if (!(await exists(path))) problems.push(`missing: ${name}`);
    else if ((await hash(path)) !== sum) problems.push(`changed: ${name}`);
  }
  for (const name of await listFiles(folder))
    if (!sums.has(name) && name !== 'files.sha256' && name !== 'bundle.json')
      problems.push(`not in the list: ${name}`);
  return { files: sums.size, problems };
}

/** Where a Windows path is inside a Windows space. Drives other than C get a folder of their own. */
export function windowsPlace(path) {
  const [, letter, rest] = /^([a-z]):\\(.+)$/i.exec(path) ?? [];
  if (!letter || rest.split('\\').some((part) => ['', '.', '..'].includes(part)))
    throw new Error(`Not a full Windows path: ${path}`);
  // Linux tells capital letters apart, and Wine writes this folder in small ones.
  const place = rest.replace(/^users(?=\\|$)/i, 'users');
  return posix.join(`drive_${letter.toLowerCase()}`, ...place.split('\\'));
}

/** Nobody else who uses this computer may read it. Some programs refuse keys that others can read. */
async function keepPrivate(path, fileMode) {
  if (!(await lstat(path)).isDirectory()) return chmod(path, fileMode);
  await chmod(path, 0o700);
  for (const name of await readdir(path)) await keepPrivate(join(path, name), fileMode);
}

async function put(from, to, fileMode) {
  let aside = null;
  if (await exists(to)) {
    aside = to + ASIDE;
    if (await exists(aside)) throw new Error(`${aside} is still there from an earlier move`);
    await rename(to, aside);
  }
  await mkdir(dirname(to), { recursive: true });
  await cp(from, to, {
    recursive: true,
    errorOnExist: true,
    force: false,
    preserveTimestamps: true,
  });
  await keepPrivate(to, fileMode);
  return aside;
}

async function restoreProgram(folder, home, program, windowsUser) {
  const placed = [];
  const kept = [];
  const space = join(SPACES, program.id).replaceAll(sep, '/');
  const registry = [];
  const usesWine = program.way !== 'linux' && program.parts.some(({ kind }) => kind === 'program');
  for (const part of program.parts) {
    if (part.failed?.length && part.kind === 'registry') continue;
    let to = null;
    if (part.to) to = part.to.replace(/^~\//, '');
    else if (usesWine && part.kind === 'registry')
      to = `${space}/registry/${posix.basename(part.path)}`;
    else if (usesWine) to = `${space}/${windowsPlace(part.windowsPath)}`;
    if (!to) {
      kept.push(part.path);
      continue;
    }
    // A single file is stored inside a folder, under its own name.
    const from = part.file ? posix.join(part.path, part.windowsPath.split('\\').pop()) : part.path;
    const mode = part.kind === 'program' ? 0o700 : 0o600;
    const aside = await put(inside(folder, from), inside(home, to), mode);
    placed.push({ what: part.what, to, aside });
    if (part.kind === 'registry') registry.push(posix.relative(space, to));
  }
  if (usesWine) {
    const main = program.parts.find(({ kind }) => kind === 'program');
    // What the launcher needs to prepare Wine before the first start.
    const note = {
      name: program.name,
      program: windowsPlace(main.windowsPath),
      windowsPath: main.windowsPath,
      windowsUser,
      registry,
    };
    await writeFile(inside(home, `${space}/space.json`), `${JSON.stringify(note, null, 2)}\n`);
  }
  return { name: program.name, way: program.way, signIn: program.signIn, usesWine, placed, kept };
}

export async function restore(folder, { home = homedir(), only } = {}) {
  const bundle = JSON.parse(await readFile(join(folder, 'bundle.json'), 'utf8'));
  if (bundle.format !== 1) throw new Error(`Unknown format: ${bundle.format}`);
  const { problems } = await check(folder);
  if (problems.length) throw new Error(`The folder is damaged:\n${problems.join('\n')}`);
  const programs = bundle.programs.filter(({ id }) => !only || only.includes(id));
  if (!programs.length) throw new Error('No program to restore');
  for (const { id } of programs)
    if (!/^[a-z0-9][a-z0-9-]*$/.test(id)) throw new Error(`Not a safe name: ${id}`);
  const results = [];
  for (const program of programs)
    results.push(await restoreProgram(folder, home, program, bundle.windowsUser));
  return results;
}

function report(results) {
  for (const { name, signIn, usesWine, placed, kept } of results) {
    console.log(`\n${name}`);
    for (const { what, to, aside } of placed)
      console.log(`  ${what}: ~/${to}${aside ? ` (what was there is now ${aside})` : ''}`);
    if (kept.length) console.log(`  Kept in the copy, not used by the new program: ${kept.length}`);
    if (usesWine)
      console.log(
        '  It runs through Wine. This has not been tested yet, so it may require its installer.',
      );
    if (signIn === 'again')
      console.log('  You must sign in again, because Windows had encrypted this sign-in.');
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      check: { type: 'boolean' },
      only: { type: 'string' },
      home: { type: 'string' },
    },
  });
  if (positionals.length !== 1) {
    console.error(
      'Usage: node migration/restore.mjs <folder> [--check] [--only id,id] [--home folder]',
    );
    process.exit(2);
  }
  try {
    const folder = resolve(positionals[0]);
    if (values.check) {
      const { files, problems } = await check(folder);
      console.log(problems.length ? problems.join('\n') : `All ${files} files are correct.`);
      process.exitCode = problems.length ? 1 : 0;
    } else report(await restore(folder, { home: values.home, only: values.only?.split(',') }));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
