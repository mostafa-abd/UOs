/** Builds the shell into one HTML file that works offline: dist/universal-os.html */
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const path = (relative) => fileURLToPath(new URL(`../${relative}`, import.meta.url));

async function bundle(entry, options = {}) {
  const result = await build({
    entryPoints: [path(entry)],
    bundle: true,
    minify: true,
    write: false,
    ...options,
  });
  return result.outputFiles[0].text.trim();
}

const [html, css, js] = await Promise.all([
  readFile(path('shell/index.html'), 'utf8'),
  bundle('shell/styles/main.css', { loader: { '.woff2': 'dataurl' } }),
  bundle('shell/src/main.js', { format: 'iife', target: 'es2022' }),
]);

const linkTag = '<link rel="stylesheet" href="styles/main.css" />';
const scriptTag = '<script type="module" src="src/main.js"></script>';
if (!html.includes(linkTag) || !html.includes(scriptTag))
  throw new Error('index.html has changed: update the build');

// Functions as replacements, because "$&" in the bundle must stay as it is.
const page = html
  .replace(linkTag, () => `<style>${css}</style>`)
  .replace(scriptTag, '')
  .replace('</body>', () => `<script>${js.replaceAll('</script', '<\\/script')}</script></body>`);

await mkdir(path('dist'), { recursive: true });
await writeFile(path('dist/universal-os.html'), page);
// The app in desktop/ packs its own copies.
await writeFile(path('desktop/shell.html'), page);
await mkdir(path('desktop/stores'), { recursive: true });
for (const file of ['index.js', 'web-apps.js'])
  await copyFile(path(`stores/${file}`), path(`desktop/stores/${file}`));
console.log(`dist/universal-os.html  ${(Buffer.byteLength(page) / 1024).toFixed(1)} KB`);
