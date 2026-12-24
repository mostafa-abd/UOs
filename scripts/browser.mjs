/** A browser without a window that draws pictures for the scripts beside this file. */
import { spawn } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const { BROWSER } = process.env;
if (!BROWSER) throw new Error('Set BROWSER to the path of Chrome or Chromium');

export const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

const profile = await mkdtemp(join(tmpdir(), 'pictures-'));
const port = 9400 + Math.floor(Math.random() * 400);
const browser = spawn(
  BROWSER,
  [
    '--headless=new',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profile}`,
    '--window-size=1366,768',
    'about:blank',
  ],
  { stdio: 'ignore' },
);

async function findPage() {
  for (let i = 0; i < 300; i++) {
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = pages.find(({ type }) => type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // The browser is still starting.
    }
    await wait(150);
  }
  throw new Error('The browser did not start');
}

const socket = new WebSocket(await findPage());
await new Promise((resolve) => (socket.onopen = resolve));
const waiting = new Map();
socket.onmessage = ({ data }) => {
  const { id, result, error } = JSON.parse(data);
  if (!waiting.has(id)) return;
  const { resolve, reject } = waiting.get(id);
  waiting.delete(id);
  if (error) reject(new Error(error.message));
  else resolve(result);
};
let lastId = 0;
export const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    waiting.set(++lastId, { resolve, reject });
    socket.send(JSON.stringify({ id: lastId, method, params }));
  });
export async function run(code) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', {
    expression: `(async () => { ${code} })()`,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
  return result.value;
}

export async function close() {
  socket.close();
  browser.kill();
  await wait(500);
  await rm(profile, { recursive: true, force: true }).catch(() => {});
}
