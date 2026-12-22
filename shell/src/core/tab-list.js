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
