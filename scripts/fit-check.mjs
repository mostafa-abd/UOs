/**
 * Copies the rules of system/data/fit.json into the check for Windows, which is one file that
 * people download alone:
 *   node scripts/fit-check.mjs
 * A test fails while the two are different.
 */
import { readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

const path = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url));
export const program = path('migration/windows/Check-Computer.cmd');
const PLACE = /(?<=\$Rules = @'\n)[^]*?(?=\n'@\n)/;

/** Each part and each list in a line of its own, so that a change is easy to see. */
export function withRules(text, { answers, parts, pci }) {
  const lines = (list) => list.join(',\n');
  const named = (all) =>
    lines(Object.entries(all).map(([id, one]) => `"${id}": ${JSON.stringify(one)}`));
  const rules = `{"answers": {\n${named(answers)}\n}, "parts": [\n${lines(parts.map((part) => JSON.stringify(part)))}\n], "pci": {\n${named(pci)}\n}}`;
  return text.replace(PLACE, () => rules);
}

export const readRules = async () =>
  JSON.parse(await readFile(path('system/data/fit.json'), 'utf8'));

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const text = await readFile(program, 'utf8');
  await writeFile(program, withRules(text.replaceAll('\r\n', '\n'), await readRules()));
}
