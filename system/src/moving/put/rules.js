/**
 * Opens a file with sign-ins and adds its cookies to this browser. The file: the 8 bytes UOSMOVE1,
 * 16 bytes salt, 12 bytes nonce, then AES-256-GCM of the JSON. The key comes from
 * PBKDF2-HMAC-SHA256, and the first 36 bytes are protected against changes too.
 */
const MARK = 'UOSMOVE1';
const HEAD = 36;

/** Nothing when the password is not the right one, or when somebody changed the file. */
export async function open(file, password, rounds = 600_000) {
  const text = new TextEncoder();
  const head = file.slice(0, HEAD);
  if (new TextDecoder().decode(head.slice(0, 8)) !== MARK) return null;
  const secret = await crypto.subtle.importKey('raw', text.encode(password), 'PBKDF2', false, [
    'deriveKey',
  ]);
  const key = await crypto.subtle.deriveKey(
    { name: 'PBKDF2', hash: 'SHA-256', salt: head.slice(8, 24), iterations: rounds },
    secret,
    { name: 'AES-GCM', length: 256 },
    false,
    ['decrypt'],
  );
  try {
    const lock = { name: 'AES-GCM', iv: head.slice(24, HEAD), additionalData: head };
    const plain = await crypto.subtle.decrypt(lock, key, file.slice(HEAD));
    return JSON.parse(new TextDecoder().decode(plain));
  } catch {
    return null;
  }
}

const hostOf = ({ domain }) => domain.replace(/^\./, '');

/** What `chrome.cookies.set` wants to know, or nothing for one that has ended. */
export function detailsOf(cookie, now) {
  const { name, value, path, secure, httpOnly, sameSite, session, expirationDate } = cookie;
  if (!session && !(expirationDate > now)) return null;
  const details = {
    url: `http${secure ? 's' : ''}://${hostOf(cookie)}${path}`,
    name,
    value,
    path,
    secure,
    httpOnly,
  };
  // Without a domain it belongs to this host alone.
  if (!cookie.hostOnly) details.domain = cookie.domain;
  if (sameSite) details.sameSite = sameSite;
  if (!session) details.expirationDate = expirationDate;
  if (cookie.partitionKey?.topLevelSite) details.partitionKey = cookie.partitionKey;
  return details;
}

const keyOf = ({ domain, path, name, partitionKey }) =>
  JSON.stringify([domain, path, name, partitionKey?.topLevelSite ?? '']);

/**
 * Adds the cookies and then asks the browser which ones it has. Says for each site how many there
 * should be and how many there are, and how many ended before.
 */
export async function putCookies({ cookies }, all, now, tell = () => {}) {
  const alive = all.filter((cookie) => detailsOf(cookie, now));
  for (const [at, cookie] of alive.entries()) {
    // One that the browser does not take is seen afterwards.
    await cookies.set(detailsOf(cookie, now)).catch(() => null);
    if (at % 100 === 0) tell(at, alive.length);
  }
  const there = new Map(
    (await cookies.getAll({ partitionKey: {} })).map((one) => [keyOf(one), one.value]),
  );
  const sites = new Map();
  for (const cookie of alive) {
    const count = sites.get(hostOf(cookie)) ?? { wanted: 0, kept: 0 };
    count.wanted += 1;
    if (there.get(keyOf(cookie)) === cookie.value) count.kept += 1;
    sites.set(hostOf(cookie), count);
  }
  return {
    ended: all.length - alive.length,
    short: alive.some(({ session }) => session),
    sites: [...sites].map(([site, count]) => ({ site, ...count })),
  };
}
