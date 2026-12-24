/**
 * Chooses which apps are tested, and shares them out to several runners:
 *
 *   node scripts/test-apps/plan.mjs "<ids, or nothing>" <popular apps of Flathub> <runners>
 *
 * Prints { linux: ["org.a.B org.c.D", …], web: ["web-x=https://…", …], windows: ["a.B", …] }.
 */
import { readFile } from 'node:fs/promises';
import { webApps, webId } from '../../stores/web-apps.js';
import { windowsApps } from '../../stores/windows-apps.js';

const [wanted = '', popular = '0', runners = '8'] = process.argv.slice(2);
const read = async (name) =>
  JSON.parse(await readFile(new URL(`../../stores/${name}`, import.meta.url), 'utf8'));
const isFlatpak = (id) => /^[A-Za-z_][\w-]*(\.\w[\w-]*){2,}$/.test(id);

const { apps } = await read('uos/index.json');
const of = (type) => apps.filter(({ from }) => from.type === type);
const pages = new Map([
  ...webApps.map(([name, , url]) => [webId(name), url]),
  ...of('web').map(({ id, from }) => [`web-${id}`, from.url]),
]);

let linux = of('flathub').map(({ from }) => from.app);
let web = [...pages.keys()];
let windows = windowsApps.map(([id]) => id);
if (wanted.trim()) {
  const names = wanted.trim().split(/[\s,]+/);
  windows = windows.filter((id) => names.includes(id) || names.includes('windows'));
  linux = names.filter((name) => isFlatpak(name) && !windows.includes(name));
  web = names.includes('web') ? web : names.filter((name) => pages.has(name));
} else if (Number(popular)) {
  const answer = await fetch(
    `https://flathub.org/api/v2/collection/popular?page=1&per_page=${Number(popular)}`,
  );
  const { hits } = await answer.json();
  linux.push(...hits.map(({ app_id: id }) => id).filter(isFlatpak));
}
linux = [...new Set(linux)];

const share = (list, count) =>
  Array.from({ length: Math.min(count, list.length) }, (_, i) =>
    list.filter((_, j) => j % count === i).join(' '),
  );
console.log(
  JSON.stringify({
    linux: share(linux, Number(runners)),
    web: share(
      web.map((id) => `${id}=${pages.get(id)}`),
      2,
    ),
    windows: share(windows, 4),
  }),
);
