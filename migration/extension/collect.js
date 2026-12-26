/** Which browser this is, with the name that "Move to Universal OS" uses for it. */
export function browserName({ brave, userAgentData, userAgent = '' }) {
  if (brave) return 'brave';
  const brands = userAgentData?.brands.map(({ brand }) => brand) ?? [];
  return brands.includes('Microsoft Edge') || / Edg\//.test(userAgent) ? 'edge' : 'chrome';
}

/** Cookies of every store of this profile, also those that belong to a site inside another one. */
async function allCookies({ cookies }) {
  const stores = await cookies.getAllCookieStores();
  // "1" is the store of private windows, which this extension is not allowed to see anyway.
  const open = stores.filter(({ id }) => id !== '1');
  const lists = await Promise.all(
    // Without partitionKey, the browser leaves out the cookies of sites inside other sites.
    open.map(({ id }) => cookies.getAll({ storeId: id, partitionKey: {} })),
  );
  return lists.flat();
}

/** The name of the file for a profile. The window "Move to Universal OS" looks for the same one. */
export function fileName(browser, profile) {
  // eslint-disable-next-line no-control-regex
  const clean = profile.replace(/[\\/:*?"<>|~%\x00-\x1f]/g, '_').trim();
  return `${browser}${clean && ` - ${clean}`}.uosmove`;
}

/** Everything that goes into the file. Passwords are not in it: a browser gives them to nobody. */
export async function collect(api, browser, profile = '') {
  const [cookies, bookmarks, history, extensions] = await Promise.all([
    allCookies(api),
    api.bookmarks.getTree(),
    // The browser gives 100 pages of the last day when it is not asked for more.
    api.history.search({ text: '', startTime: 0, maxResults: 0x7fffffff }),
    api.management.getAll(),
  ]);
  return {
    version: 1,
    browser,
    profile,
    cookies,
    bookmarks,
    history: history.filter(({ url }) => !url?.startsWith(`chrome-extension://${api.runtime.id}/`)),
    extensions: extensions
      .filter(({ id, type }) => type === 'extension' && id !== api.runtime.id)
      .map(({ id, name, enabled }) => ({ id, name, enabled })),
  };
}
