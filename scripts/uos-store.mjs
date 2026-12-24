/**
 * Makes stores/uos/index.json, the catalogue of the uos Store, from one file for each app:
 *
 *   stores/uos/apps/<id>.json                       apps that we chose, or that somebody proposed
 *   <folder>/store-entry.json, apps/<folder>/…      apps that are made in this repository
 *
 *   npm run store              writes the index
 *   npm run store -- --check   only looks, and fails when something is wrong or the index is old
 */
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { format } from 'prettier';
import { problemsInApp } from '../stores/uos/check.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const INDEX = join(root, 'stores/uos/index.json');
const LEFT_OUT = new Set(['node_modules', 'dist', 'stores', 'out']);

const folders = async (place) =>
  (await readdir(join(root, place), { withFileTypes: true }).catch(() => []))
    .filter((entry) => entry.isDirectory() && !entry.name.startsWith('.'))
    .filter((entry) => !LEFT_OUT.has(entry.name))
    .map((entry) => join(place, entry.name));

/** Every file with an app: { file, app }. */
export async function readApps() {
  const own = (await readdir(join(root, 'stores/uos/apps')))
    .filter((name) => name.endsWith('.json'))
    .map((name) => join('stores/uos/apps', name));
  const made = [...(await folders('.')), ...(await folders('apps'))].map((folder) =>
    join(folder, 'store-entry.json'),
  );
  const found = [];
  for (const file of [...own, ...made]) {
    const text = await readFile(join(root, file), 'utf8').catch(() => null);
    if (text === null) continue;
    try {
      found.push({ file: file.replaceAll('\\', '/'), app: JSON.parse(text) });
    } catch (error) {
      throw new Error(`${file} is not JSON`, { cause: error });
    }
  }
  return found;
}

/** The text of the index, and what is wrong with the apps in it. */
export async function makeIndex() {
  const schema = JSON.parse(await readFile(join(root, 'stores/uos/schema.json'), 'utf8'));
  const found = await readApps();
  const problems = found.flatMap(({ file, app }) => [
    ...problemsInApp(app, schema).map((problem) => `${file}: ${problem}`),
    ...(file.startsWith('stores/') && !file.endsWith(`/${app.id}.json`)
      ? [`${file}: the file has to be called ${app.id}.json`]
      : []),
  ]);
  const ids = found.map(({ app }) => app.id);
  for (const id of ids.filter((id, i) => ids.indexOf(id) !== i))
    problems.push(`${id}: is there twice`);
  const apps = found
    .map(({ app: { $schema: _, ...app } }) => app)
    .sort((a, b) => (a.id < b.id ? -1 : 1));
  const index = { $schema: './schema.json', version: 1, apps };
  const text = await format(JSON.stringify(index), { parser: 'json', printWidth: 100 });
  return { text, problems, count: apps.length };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { text, problems, count } = await makeIndex();
  const old = await readFile(INDEX, 'utf8').catch(() => '');
  const isOld = old.replaceAll('\r\n', '\n') !== text;
  if (process.argv.includes('--check')) {
    if (isOld) problems.push('stores/uos/index.json is old. Run: npm run store');
  } else if (!problems.length) await writeFile(INDEX, text);
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exitCode = 1;
  } else console.log(`stores/uos/index.json: ${count} apps`);
}
