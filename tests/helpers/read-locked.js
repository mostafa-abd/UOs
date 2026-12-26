/** Opens the folder "locked" of a package, for the tests. A blob is refused before a byte of it is opened. */
import { createDecipheriv, createHash, createHmac, pbkdf2Sync, timingSafeEqual } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const keys = new Map();
function getKeys(password, salt) {
  const name = `${salt.toString('hex')} ${password}`;
  if (!keys.has(name)) keys.set(name, pbkdf2Sync(password, salt, 600_000, 64, 'sha256'));
  return keys.get(name);
}

export function openBlob(file, password) {
  // The start, one block and the HMAC.
  if (file.length < 88 || file.length % 16 !== 8 || file.toString('latin1', 0, 8) !== 'UOSLOCK1')
    throw new Error('Not a locked file');
  const both = getKeys(password, file.subarray(8, 24));
  const mac = createHmac('sha256', both.subarray(32)).update(file.subarray(0, -32)).digest();
  if (!timingSafeEqual(mac, file.subarray(-32)))
    throw new Error('The password is wrong, or the file was changed');
  const box = createDecipheriv('aes-256-cbc', both.subarray(0, 32), file.subarray(24, 40));
  return Buffer.concat([box.update(file.subarray(40, -32)), box.final()]);
}

/** Every entry of the index, with its content in `data`. */
export function openLocked(folder, password) {
  const index = JSON.parse(openBlob(readFileSync(join(folder, 'index')), password).toString());
  if (index.version !== 1) throw new Error(`Unknown version: ${index.version}`);
  return index.files.map((entry) => {
    if (!/^\d{4,}$/.test(entry.blob)) throw new Error(`Not a name of a locked file: ${entry.blob}`);
    const data = openBlob(readFileSync(join(folder, entry.blob)), password);
    const sum = createHash('sha256').update(data).digest('hex');
    if (data.length !== entry.bytes || sum !== entry.sha256)
      throw new Error(`This is not the file the index names: ${entry.blob}`);
    return { ...entry, data };
  });
}
