/**
 * Opens a file with sign-ins, for the tests:
 *   node tests/helpers/read-uosmove.js edge.uosmove "the password"   prints how much is in it
 */
import { createDecipheriv, pbkdf2Sync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function open(file, password) {
  if (file.length < 52 || file.toString('latin1', 0, 8) !== 'UOSMOVE1')
    throw new Error('Not a file with sign-ins');
  const key = pbkdf2Sync(password, file.subarray(8, 24), 600_000, 32, 'sha256');
  const box = createDecipheriv('aes-256-gcm', key, file.subarray(24, 36));
  box.setAAD(file.subarray(0, 36));
  box.setAuthTag(file.subarray(-16));
  let text;
  try {
    text = Buffer.concat([box.update(file.subarray(36, -16)), box.final()]).toString('utf8');
  } catch {
    throw new Error('The password is wrong, or the file was changed');
  }
  const data = JSON.parse(text);
  if (data.version !== 1) throw new Error(`Unknown version: ${data.version}`);
  return data;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { browser, cookies, history, extensions } = open(
    readFileSync(process.argv[2]),
    process.argv[3],
  );
  console.log({
    browser,
    cookies: cookies.length,
    history: history.length,
    extensions: extensions.length,
  });
}
