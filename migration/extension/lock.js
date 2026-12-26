/**
 * Locks data with a password. The file: the 8 bytes UOSMOVE1, 16 bytes salt, 12 bytes nonce, then
 * AES-256-GCM of the JSON. The key comes from PBKDF2-HMAC-SHA256, and the first 36 bytes are
 * protected against changes too.
 */
export const MARK = 'UOSMOVE1';
export const ROUNDS = 600_000;

export async function lock(data, password) {
  const text = new TextEncoder();
  const head = new Uint8Array(36);
  head.set(text.encode(MARK));
  crypto.getRandomValues(head.subarray(8));
  const secret = await crypto.subtle.importKey('raw', text.encode(password), 'PBKDF2', false, [
    'deriveKey',
  ]);
  const key = await crypto.subtle.deriveKey(
    { name: 'PBKDF2', hash: 'SHA-256', salt: head.slice(8, 24), iterations: ROUNDS },
    secret,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt'],
  );
  const locked = await crypto.subtle.encrypt(
    { name: 'AES-GCM', iv: head.slice(24, 36), additionalData: head },
    key,
    text.encode(JSON.stringify(data)),
  );
  const file = new Uint8Array(head.length + locked.byteLength);
  file.set(head);
  file.set(new Uint8Array(locked), head.length);
  return file;
}
