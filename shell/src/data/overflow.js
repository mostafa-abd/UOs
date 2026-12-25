/** What goes behind an arrow when a row has more than the display can show, with no DOM. */

/** The dock never gets smaller icons than the slider in System Settings offers. */
export const LEAST_ICON = 36;

/** Which of the dock goes first. What is open can be seen for the longest time. */
const rankOf = ({ kind, isOpen }) => (kind === 'window' ? 3 : isOpen ? 2 : kind === 'file' ? 1 : 0);

/**
 * Chooses what the dock leaves out, so that `places` are enough: the last ones of the least
 * important first. An item is { key, kind: 'app' | 'file' | 'window', isOpen, isFixed }.
 */
export function leftOut(items, places) {
  const many = items.length - places;
  if (many <= 0) return new Set();
  const order = items
    .map((item, at) => ({ item, at }))
    .filter(({ item }) => !item.isFixed)
    .sort((a, b) => rankOf(a.item) - rankOf(b.item) || b.at - a.at);
  return new Set(order.slice(0, many).map(({ item }) => item.key));
}

/**
 * The order that is kept after somebody moved an icon. What is out of sight stays in front of the
 * same neighbour, or at the end.
 */
export function withHidden(before, shown, hidden) {
  const all = [...shown];
  for (const [at, value] of before.entries()) {
    if (!hidden.has(value) || all.includes(value)) continue;
    const next = before.slice(at + 1).find((other) => shown.includes(other) && !hidden.has(other));
    all.splice(next === undefined ? all.length : all.indexOf(next), 0, value);
  }
  return all;
}

/**
 * Chooses the signs of the menu bar that go behind the arrow. Each is { id, width, rank }, and those
 * without a rank always stay. `room` is what all of them may take, and `arrow` what the arrow takes.
 */
export function tuckedSigns(signs, room, arrow) {
  const tucked = new Set();
  let width = signs.reduce((sum, sign) => sum + sign.width, 0);
  if (width <= room) return tucked;
  width += arrow;
  for (const sign of signs.filter(({ rank }) => rank).sort((a, b) => a.rank - b.rank)) {
    if (width <= room) break;
    width -= sign.width;
    tucked.add(sign.id);
  }
  return tucked;
}
