import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, sep } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('helpers/move-package.ps1', import.meta.url));
const options = { skip: process.platform !== 'win32' && 'it runs in Windows' };
const kinds = ['normal', 'trial', 'running', 'full', 'inside', 'used', 'badfile', 'stop', 'open'];
const roots = [];
after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));

let made;
/** Packs a small made-up computer in each of these ways, and gives what is in the packages. */
function pack(kind) {
  made ??= makeAll();
  const { root, results } = made;
  const folder = join(root, kind, 'Universal OS Move');
  const move = existsSync(join(folder, 'move.json'))
    ? JSON.parse(readFileSync(join(folder, 'move.json'), 'utf8'))
    : null;
  const names = existsSync(folder)
    ? readdirSync(folder, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => relative(folder, join(entry.parentPath, entry.name)).replaceAll(sep, '/'))
    : [];
  return { root, result: results[kinds.indexOf(kind)], folder, move, names };
}

function makeAll() {
  const root = realpathSync.native(mkdtempSync(join(tmpdir(), 'uos-move-')));
  roots.push(root);
  const words = ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', script, '-Root', root];
  const run = spawnSync('powershell.exe', [...words, '-Case', kinds.join(',')], {
    encoding: 'utf8',
  });
  assert.equal(run.stderr, '');
  return { root, results: JSON.parse(run.stdout) };
}

/** What every package must keep to, whatever is in it. */
function checkPackage({ folder, move, names }) {
  const lines = readFileSync(join(folder, 'files.sha256'), 'utf8').split('\n').filter(Boolean);
  const listed = lines.map((line) => line.slice(66));
  assert.deepEqual(listed, listed.toSorted());
  assert.deepEqual(
    names.filter((name) => !/^(move\.json|files\.sha256)$/.test(name)).toSorted(),
    listed,
  );
  for (const line of lines) {
    const bytes = readFileSync(join(folder, line.slice(66)));
    assert.equal(createHash('sha256').update(bytes).digest('hex'), line.slice(0, 64), line);
    if (!line.includes('  signin/')) assert.doesNotMatch(bytes.toString(), /secret-/, line);
  }
  const paths = move.files.map(({ from }) => from);
  assert.equal(new Set(paths).size, paths.length);
  for (const a of paths)
    for (const b of paths) assert.ok(!a.startsWith(`${b}\\`), `${a} is in ${b}`);
  for (const { id, way, expect, why, parts } of move.programs) {
    assert.match(id, /^[a-z0-9][a-z0-9-]*$/);
    assert.ok(['linux', 'wine', 'web', 'alternative', 'unknown'].includes(way), id);
    assert.ok(['ready', 'ask', 'no'].includes(expect) && why, id);
    for (const part of parts) {
      assert.match(part.to, /^~\/[^/]/);
      if (part.in) assert.ok(existsSync(join(folder, part.in)), part.in);
    }
  }
}

const short = (path, root) => path.slice(root.length + 1).replaceAll('\\', '/');

test('a real move: files stay in place, programs and sign-ins come along', options, () => {
  const all = pack('normal');
  assert.equal(all.result.error, undefined);
  checkPackage(all);
  const { move, root, names } = all;
  const files = Object.fromEntries(move.files.map((file) => [short(file.from, root), file]));
  assert.deepEqual(Object.keys(files).toSorted(), [
    'c/Games/notes.txt',
    'c/Old stuff/a.txt',
    'c/Old stuff/b.txt',
    'c/Program Files/Lost',
    'c/Users/Name/.tool',
    'c/Users/Name/AppData',
    'c/Users/Name/Documents',
    'c/Users/Name/Downloads',
    'c/Users/Name/Work',
    'c/holiday.mp4',
    'e/Series',
  ]);
  for (const file of move.files) assert.equal(file.place, 'stays');
  assert.ok(!names.some((name) => name.startsWith('files/')));
  const documents = files['c/Users/Name/Documents'];
  assert.deepEqual([documents.keep, documents.decided, documents.to], [true, true, '~/Documents']);
  assert.equal(files['c/Users/Name/Downloads'].keep, false);
  assert.equal(files['c/Old stuff/a.txt'].keep, false);
  // Nobody decided about these, so they are kept and named.
  for (const name of ['c/Users/Name/Work', 'c/Games/notes.txt', 'c/Program Files/Lost', 'e/Series'])
    assert.deepEqual([files[name].keep, files[name].decided], [true, false], name);
  assert.equal(files['e/Series'].to, null);

  const programs = Object.fromEntries(move.programs.map((program) => [program.id, program]));
  assert.deepEqual(
    [programs.edge.expect, programs.edge.signin, programs.edge.parts.length],
    ['ready', 'signin/edge.uosmove', 3],
  );
  assert.deepEqual(
    [programs.vlc.keep, programs.vlc.data, programs.vlc.expect],
    [false, false, 'no'],
  );
  assert.equal(programs.sharex.expect, 'no');
  // It opens an account, so it is named and not copied.
  assert.deepEqual([programs.telegram.expect, programs.telegram.parts], ['ask', []]);
  const lost = move.left.find(({ program }) => program === 'telegram');
  assert.equal(lost.to, '~/.local/share/TelegramDesktop/tdata');
  assert.ok(move.left.some(({ from }) => from.endsWith('Notes\\Network\\Cookies')));
  // The other drive stays, so its program is not copied.
  assert.equal(programs['big-game'].parts[0].in, null);
});

test('a trial copies what was chosen, and nothing else', options, () => {
  const all = pack('trial');
  assert.equal(all.result.error, undefined);
  checkPackage(all);
  const { move, root, names } = all;
  assert.equal(move.trial, true);
  const placed = move.files.filter(({ place }) => place === 'package');
  assert.deepEqual(placed.map(({ from }) => short(from, root)).toSorted(), [
    'c/Old stuff/b.txt',
    'c/Users/Name/Documents',
    'c/holiday.mp4',
  ]);
  for (const file of placed) assert.ok(existsSync(join(all.folder, file.in)), file.in);
  assert.ok(names.some((name) => name.endsWith('/Documents/old/note.txt')));
  assert.ok(move.left.some(({ from }) => from.endsWith('old\\.npmrc')));
  assert.ok(move.programs.find(({ id }) => id === 'big-game').parts[0].in);
});

test('what could go wrong is said before anything is written', options, () => {
  for (const [kind, text] of [
    ['running', /Close these programs first: Notes/],
    ['full', /not enough space/],
    ['inside', /cannot be created inside/],
    ['used', /not empty/],
    ['badfile', /does not contain sign-ins/],
  ]) {
    const { result, names } = pack(kind);
    assert.match(result.error ?? '', text, kind);
    assert.deepEqual(names, kind === 'used' ? ['mine'] : [], kind);
  }
});

test('a copy that was stopped is not a package, and a busy file is named', options, () => {
  const stopped = pack('stop');
  assert.match(stopped.result.error, /Stopped/);
  assert.deepEqual(stopped.names, [], 'nothing half is left');
  const busy = pack('open');
  assert.equal(busy.result.error, undefined);
  checkPackage(busy);
  assert.ok(busy.move.left.some(({ from }) => from.endsWith('open.xml')));
});
