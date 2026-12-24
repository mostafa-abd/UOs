/**
 * What runs on this computer, for the app Activity. The computer only counts up, see
 * system/src/processes.rs. What happened between two looks is worked out here.
 */
import { appName } from './apps.js';
import { ANDROID_WINDOW } from './live-apps.js';
import { isOfficeApp } from './office.js';
import { shellId } from './store-ids.js';

/** Groups that are no app. Only the processes in "other" can be ended one by one. */
const NAMES = {
  desktop: 'Universal OS',
  system: 'System',
  other: 'Other Processes',
  wine: 'Windows Support',
  android: 'Android',
};
export const isFixed = (group) => group === 'desktop' || group === 'system';

/** The id of the app in the shell that a group stands for, or null. */
export function appOf(group) {
  const [kind, name] = [group.split(':')[0], group.slice(group.indexOf(':') + 1)];
  if (kind === 'flatpak') return shellId(`linux-${name}`);
  if (kind === 'wine') return name === 'wine' ? 'wine' : `win-${name}`;
  if (kind === 'android') return ANDROID_WINDOW;
  return ['browser', 'terminal', 'player'].includes(kind) || isOfficeApp(kind) ? kind : null;
}

export function groupName(group) {
  if (NAMES[group]) return NAMES[group];
  const name = appName(appOf(group));
  // An app without an entry of its own, such as a helper that another one brought along.
  return name === 'App' ? group.slice(group.lastIndexOf('.') + 1).replace(/^wine:/, '') : name;
}

const keyOf = ({ id, start }) => `${id}-${start}`;
const share = (part, all) => (all > 0 ? Math.min(100, Math.max(0, (part / all) * 100)) : 0);

/**
 * Puts two looks together. Without an earlier one there is no use of the processor yet, so `cpu`
 * and everything per second is null. 100 percent is the whole computer with all its cores.
 */
export function compare(before, now) {
  const seconds = before ? (now.at - before.at) / 1000 : 0;
  const isNews = seconds > 0;
  const time = isNews ? now.time - before.time : 0;
  const rate = (key) => (isNews ? Math.max(0, now[key] - before[key]) / seconds : null);
  const old = new Map(before?.processes.map((one) => [keyOf(one), one.time]));
  const processes = now.processes.map((one) => {
    // Everything that a new process has used was used since the last look.
    const used = one.time - (old.get(keyOf(one)) ?? 0);
    return { ...one, key: keyOf(one), cpu: isNews ? share(used, time) : null };
  });
  return {
    cpu: isNews ? share(now.busy - before.busy, time) : null,
    memory: now.memory - now.free,
    memoryTotal: now.memory,
    swap: now.swap - now.swapFree,
    swapTotal: now.swap,
    squeezed: now.squeezed,
    read: rate('read'),
    written: rate('written'),
    come: rate('come'),
    gone: rate('gone'),
    processes,
  };
}

/** One row for each app: { key, name, cpu, memory, count }. */
export function groupsOf(processes) {
  const groups = new Map();
  for (const { group, cpu, memory } of processes) {
    const row = groups.get(group) ?? { key: group, group, name: groupName(group), count: 0 };
    row.count++;
    row.memory = (row.memory ?? 0) + memory;
    row.cpu = cpu == null ? null : (row.cpu ?? 0) + cpu;
    groups.set(group, row);
  }
  return [...groups.values()];
}

/** `by` is 'name', 'cpu' or 'memory'. Equal rows are in the order of their names. */
export function arrange(rows, { by, up, wanted }) {
  const words = wanted.trim().toLowerCase();
  const found = words
    ? rows.filter(({ name, about = '' }) => `${name} ${about}`.toLowerCase().includes(words))
    : [...rows];
  const byName = (a, b) => a.name.localeCompare(b.name, 'en') || a.key.localeCompare(b.key, 'en');
  const way = up ? 1 : -1;
  // What is shown as the same number stays in its place, so the list does not jump around.
  const shown = { cpu: (row) => Math.round((row.cpu ?? 0) * 10), memory: (row) => row.memory };
  return found.sort((a, b) =>
    by === 'name' ? way * byName(a, b) : way * (shown[by](a) - shown[by](b)) || byName(a, b),
  );
}

/* ---------- Samples ---------- */

/** [group, name, memory in MB, processor time for each second] */
const running = [
  ['desktop', 'labwc', 48, 1.1],
  ['desktop', 'brave', 212, 2.6],
  ['desktop', 'universal-os-br', 9, 0.1],
  ['desktop', 'pipewire', 11, 0.3],
  ['browser', 'brave', 131, 1.2],
  ['browser', 'brave', 184, 5.4],
  ['terminal', 'foot', 14, 0.1],
  ['terminal', 'bash', 4, 0],
  ['flatpak:org.gimp.GIMP', 'gimp-3.0', 236, 2.2],
  ['flatpak:org.videolan.VLC', 'vlc', 88, 6.8],
  ['other', 'syncthing', 41, 0.4],
  ['system', 'systemd', 12, 0.1],
  ['system', 'NetworkManager', 15, 0.1],
];

/** An invented computer that goes on counting, for the browser and the test app. */
export function sampleLook(at = Date.now()) {
  const second = at / 1000;
  const wave = (speed, i = 0) => 1 + 0.6 * Math.sin(second / speed + i);
  // Totals may only grow, so each one is the sum of a steady part and a small wave.
  const grown = (each, speed, i) => each * (second + 0.6 * speed * Math.sin(second / speed + i));
  const processes = running.map(([group, name, memory, each], i) => ({
    id: 400 + i * 37,
    start: 100 + i,
    name,
    group,
    time: grown(each * 4, 5 + i, i),
    memory: Math.round(memory * 1e6 * (0.97 + 0.03 * wave(9, i))),
  }));
  const used = processes.reduce((sum, one) => sum + one.time, 0);
  return {
    at,
    busy: used,
    time: 400 * second,
    memory: 4e9,
    free: Math.round(2.62e9 + 4e7 * wave(11)),
    swap: 2e9,
    swapFree: 1.84e9,
    squeezed: 5.2e7,
    read: grown(140_000, 4, 0),
    written: grown(60_000, 7, 1),
    come: grown(310_000, 6, 2),
    gone: grown(24_000, 5, 3),
    processes,
  };
}
