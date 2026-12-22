/** Makes a folder with the finished app: dist/app/Universal OS-<system>-<processor> */
import { fileURLToPath } from 'node:url';
import { packager } from '@electron/packager';

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));

const folders = await packager({
  dir: path('.'),
  out: path('../dist/app'),
  name: 'Universal OS',
  icon: path('icon'),
  asar: true,
  overwrite: true,
  prune: true,
  ignore: [/^\/package\.js$/, /^\/package-lock\.json$/],
});
console.log(folders.join('\n'));
