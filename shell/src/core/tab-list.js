/** The order of tabs, without a page. A tab is any object with an `id`. */

/** Puts a new tab right after the one in front. */
export function addTab(tabs, current, tab) {
  const at = tabs.findIndex((one) => one.id === current) + 1;
  return [...tabs.slice(0, at), tab, ...tabs.slice(at)];
}

/** `next` is the tab that comes to the front: the one after it, or else the one before it. */
export function removeTab(tabs, id) {
  const at = tabs.findIndex((one) => one.id === id);
  const rest = tabs.filter((one) => one.id !== id);
  return { tabs: rest, next: rest[at] ?? rest.at(-1) ?? null };
}

export function moveItem(list, from, to) {
  const result = [...list];
  result.splice(to, 0, ...result.splice(from, 1));
  return result;
}

/** So many tabs come back after a restart. */
const MOST_BACK = 40;

/**
 * What is stored of the tabs of a window: { tabs, at }, or null. `keep(tab)` gives what brings one
 * back, or nothing for a tab that cannot come back.
 */
export function keepTabs(tabs, front, keep) {
  const kept = tabs.map((tab) => [tab, keep(tab)]).filter(([, one]) => one);
  if (!kept.length) return null;
  const at = kept.findIndex(([tab]) => tab === front);
  return { tabs: kept.map(([, one]) => one), at: Math.max(0, at) };
}

/** The way back: the values of each tab, and which one is in front. `take(one)` checks them. */
export function takeTabs({ tabs, at }, take) {
  const taken = tabs
    .slice(0, MOST_BACK)
    .map((one, i) => [i, one && take(one)])
    .filter(([, values]) => values);
  const front = taken.findIndex(([i]) => i === at);
  return { list: taken.map(([, values]) => values), front: Math.max(0, front) };
}
