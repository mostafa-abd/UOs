/**
 * Tries the stores from a terminal.
 *
 *   node stores/cli.mjs apple whatsapp      searches one store: linux, microsoft or apple
 *   node stores/cli.mjs versions firefox    finds iPhone and Mac apps in the other stores
 *   node stores/cli.mjs installer XPDM1ZW6815MQM
 */
import { installer, otherVersions, search, stores } from './index.js';

const [command, ...rest] = process.argv.slice(2);
const query = rest.join(' ');
const line = ({ name, maker, way, id, price }) =>
  `${name}${price ? ` (${price})` : ''} · ${maker} · ${way} · ${id}`;

if (Object.hasOwn(stores, command) && query) {
  for (const app of await search(command, query)) console.log(line(app));
} else if (command === 'versions' && query) {
  for (const app of (await search('apple', query)).slice(0, 5)) {
    console.log(line(app));
    for (const other of await otherVersions(app)) console.log(`   -> ${line(other)}`);
  }
} else if (command === 'installer' && query) {
  console.log((await installer(query)) ?? 'It has no installer of its own');
} else {
  console.error('Usage: node stores/cli.mjs <linux|microsoft|apple|versions|installer> <words>');
  process.exitCode = 2;
}
