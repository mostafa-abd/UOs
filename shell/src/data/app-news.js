/** New versions of installed apps, from every store that tells about them. */
import { prefs } from '../core/prefs.js';
import { call } from '../core/system.js';
import { sizesOfApps } from './real-apps.js';
import { flathubId, isWindowsProgram, shellId, windowsId } from './store-ids.js';
import { uosApps, uosBundle, uosEntry } from './uos-store.js';

const numbers = (version) => String(version).match(/\d+/g)?.map(Number) ?? [];

/** Whether the first version is newer than the second. Makers write them in many ways. */
export function isNewer(one, other) {
  const [a, b] = [numbers(one), numbers(other)];
  for (let at = 0; at < Math.max(a.length, b.length); at++) {
    const more = (a[at] ?? 0) - (b[at] ?? 0);
    if (more) return more > 0;
  }
  return false;
}

/** Linux apps from Flathub. Parts that several apps share are counted, but have no names. */
function linuxNews(list) {
  const isBundle = (id) => uosBundle(shellId(`linux-${id}`));
  const apps = list
    .filter(({ id, app }) => app && !isBundle(id))
    .map(({ id, version, download }) => ({ id: shellId(`linux-${id}`), version, download }));
  const parts = list.filter(({ app }) => !app);
  return {
    apps: apps.filter(({ id }) => prefs.installed.includes(id)),
    parts: {
      count: parts.length,
      download: parts.reduce((sum, { download }) => sum + (download ?? 0), 0),
    },
  };
}

/** Apps of the uos Store that are a file: another file in the catalogue is a new version. */
const bundleNews = (installed) =>
  uosApps()
    .filter((id) => uosBundle(id) && prefs.installed.includes(id))
    .flatMap((id) => {
      const { from } = uosEntry(id);
      const here = installed[from.app];
      return here && here.sha256 !== from.sha256
        ? [{ id, version: from.version, old: here.version, download: from.size }]
        : [];
    });

async function windowsNews(details) {
  const programs = prefs.installed
    .filter(isWindowsProgram)
    .map((id) => ({
      id,
      from: windowsId(prefs.liveApps[id]?.from ?? ''),
      old: details.windows[id]?.version,
    }))
    .filter(({ from, old }) => from && old);
  if (!programs.length) return [];
  const newest = await call('wine.versions', [...new Set(programs.map(({ from }) => from))]);
  // Programs of one installer share a space, and get their new version together.
  const seen = new Set();
  return programs.flatMap(({ id, from, old }) => {
    if (seen.has(from) || !isNewer(newest[from] ?? '', old)) return [];
    seen.add(from);
    return [{ id, version: newest[from], old }];
  });
}

/** { apps: [{ id, version, old, download }], parts: { count, download }, problem }. */
export async function findNews() {
  const details = await sizesOfApps();
  const [linux, bundles, windows] = await Promise.allSettled([
    call('store.news').then(linuxNews),
    call('store.bundles').then(bundleNews),
    windowsNews(details),
  ]);
  const { apps = [], parts = { count: 0, download: 0 } } = linux.value ?? {};
  const problem = [linux, bundles, windows].find(({ status }) => status === 'rejected')?.reason;
  const known = (id) => details.linux[flathubId(id)]?.version;
  return {
    apps: [...apps, ...(bundles.value ?? []), ...(windows.value ?? [])].map((app) => ({
      ...app,
      old: app.old ?? known(app.id),
    })),
    parts,
    problem: problem?.message ?? '',
  };
}
