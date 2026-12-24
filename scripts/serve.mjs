/** Development server for the shell. No bundling, so a reload shows the last edit. */
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../shell', import.meta.url));
/** The lists of the Store are next to the shell, because other programs read them too. */
const stores = fileURLToPath(new URL('../stores', import.meta.url));
const port = Number(process.env.PORT ?? 8765);
const types = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
};

createServer(async (request, response) => {
  try {
    const { pathname } = new URL(request.url, 'http://localhost');
    const path = decodeURIComponent(pathname === '/' ? '/index.html' : pathname);
    const [base, rest] = path.startsWith('/stores/') ? [stores, path.slice(7)] : [root, path];
    const file = normalize(join(base, rest));
    if (!file.startsWith(base + sep) || !(await stat(file)).isFile()) throw new Error('Not found');
    response.writeHead(200, {
      'Content-Type': types[extname(file)] ?? 'application/octet-stream',
      'Cache-Control': 'no-store',
    });
    createReadStream(file).pipe(response);
  } catch {
    response.writeHead(404).end('Not found');
  }
}).listen(port, '127.0.0.1', () => console.log(`Universal OS shell: http://localhost:${port}`));
