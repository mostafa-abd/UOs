/**
 * Puts the results of the runners into stores/tested.json, which the Store shows.
 *
 *   node scripts/test-apps/merge.mjs <folder with results-*.json>
 *
 * stores/test-notes.json holds what a person saw on the pictures, and wins: a window that only
 * shows an error is no app that works. A note counts for the version it was written for. The
 * result "unsure" takes an app out of the list, when a picture tells nothing.
 */
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { format } from 'prettier';

const place = (name) => fileURLToPath(new URL(`../../stores/${name}`, import.meta.url));
const read = async (path, other) =>
  JSON.parse(await readFile(path, 'utf8').catch(() => JSON.stringify(other)));

const whole = (value, most) =>
  Number.isFinite(value) && value >= 0 && value <= most ? Math.round(value) : undefined;

/** The runners ran strange programs, so nothing from them is taken without a look. */
export function clean(id, found) {
  if (!/^(linux|web|microsoft|winget)-[\w.+-]{1,120}$/.test(id)) return null;
  if (!/^20\d\d-\d\d-\d\d$/.test(found?.date) || !['works', 'fails'].includes(found.result))
    return null;
  const reasons = ['memory', 'window', 'ended', 'empty', 'install', 'page'];
  const version = String(found.version ?? '').replace(/[^\w.+~:-]/g, '');
  return JSON.parse(
    JSON.stringify({
      result: found.result,
      date: found.date,
      version: version.slice(0, 40) || undefined,
      why: reasons.includes(found.why) ? found.why : undefined,
      memory: whole(found.memory, 1e5) || undefined,
      disk: whole(found.disk, 1e6) || undefined,
      seconds: whole(found.seconds, 1e4),
    }),
  );
}

/** One list out of the old one, the new results and the notes. */
export function combine(old, results, notes) {
  const apps = { ...old };
  for (const [id, found] of results) {
    const answer = clean(id, found);
    if (answer) apps[id] = answer;
  }
  for (const [id, note] of Object.entries(notes)) {
    const app = apps[id];
    if (!app || (note.version && note.version !== app.version)) continue;
    if (note.result === 'unsure') {
      delete apps[id];
      continue;
    }
    if (note.result) app.result = note.result;
    if (note.result === 'works') delete app.why;
    delete app.problem;
    if (note.problem) app.problem = note.problem;
  }
  return Object.fromEntries(Object.entries(apps).sort(([a], [b]) => (a < b ? -1 : 1)));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const folder = process.argv[2];
  const files = folder ? await readdir(folder, { recursive: true }) : [];
  const results = [];
  for (const file of files.filter((name) => /results-[^/\\]+\.json$/.test(name)))
    results.push(...Object.entries(await read(join(folder, file), {})));
  const old = await read(place('tested.json'), { apps: {} });
  const notes = await read(place('test-notes.json'), {});
  const apps = combine(old.apps, results, notes);
  const text = await format(JSON.stringify({ version: 1, apps }), {
    parser: 'json',
    printWidth: 200,
  });
  await writeFile(place('tested.json'), text);
  const good = Object.values(apps).filter(({ result }) => result === 'works').length;
  console.log(`${Object.keys(apps).length} apps tested, ${good} work`);
}
