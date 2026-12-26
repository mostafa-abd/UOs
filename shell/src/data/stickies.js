/** Sticky notes on the desktop: { id, text, color, x, y, w, h }. The last one lies on top. */
export const papers = {
  yellow: ['Yellow', '#fff0a0', '#f9e27a'],
  blue: ['Blue', '#cde8ff', '#abd6fb'],
  green: ['Green', '#d3f3c6', '#b3e5a0'],
  pink: ['Pink', '#ffd5e1', '#fbb6ca'],
  purple: ['Purple', '#e5daff', '#cfbdf9'],
  gray: ['Gray', '#eeeef1', '#d9d9de'],
};
export const SMALLEST = [150, 110];
const USUAL = [230, 200];
/** So much of a note stays on the screen, so that it can always be taken. */
const STAYS = 70;

const between = (low, value, high) => Math.max(low, Math.min(value, high));

/** Where a note is on this screen. Its own place is kept for a larger screen. */
export function placeOf({ x, y, w = USUAL[0], h = USUAL[1] }, { width, height, top }) {
  const wide = between(SMALLEST[0], w, Math.max(SMALLEST[0], width - 16));
  const tall = between(SMALLEST[1], h, Math.max(SMALLEST[1], height - top - 16));
  return {
    x: Math.round(between(STAYS - wide, x, width - STAYS)),
    y: Math.round(between(top, y, Math.max(top, height - STAYS))),
    ...{ w: Math.round(wide), h: Math.round(tall) },
  };
}

/** The first place in the upper part of the screen where a new note covers no other one. */
function freePlace(notes, { width, height, top }) {
  const [w, h] = USUAL;
  const covers = (x, y) =>
    notes
      .map((note) => ({ w, h, ...note }))
      .some(
        (n) => x < n.x + n.w + 10 && x + w + 10 > n.x && y < n.y + n.h + 10 && y + h + 10 > n.y,
      );
  // Widgets are on the left and files on the right.
  for (let y = top + 50; y < height - h - 110; y += 30)
    for (let x = Math.max(20, Math.min(400, width - w - 140)); x < width - w - 120; x += 30)
      if (!covers(x, y)) return [x, y];
  return null;
}

const newId = (notes) => Math.max(0, ...notes.map((note) => note.id)) + 1;

/** A deleted note comes back. A newer one can have its number by now. */
export const withBack = (notes, note) => [
  ...notes,
  notes.some(({ id }) => id === note.id) ? { ...note, id: newId(notes) } : note,
];

/** A new note, at `at` or where there is room, in the color of the last one. */
export function withNew(notes, area, at) {
  const id = newId(notes);
  const isTaken = (x, y) =>
    notes.some((note) => Math.abs(note.x - x) < 12 && Math.abs(note.y - y) < 12);
  let [x, y] = at ?? freePlace(notes, area) ?? [area.width / 2 - USUAL[0] / 2, area.top + 70];
  for (let step = 0; step < 20 && isTaken(x, y); step++) [x, y] = [x + 26, y + 26];
  const color = notes.at(-1)?.color ?? 'yellow';
  const note = { id, text: '', color, ...placeOf({ x, y }, area) };
  return { notes: [...notes, note], note };
}

export const onTop = (notes, id) => {
  const note = notes.find((one) => one.id === id);
  return !note || notes.at(-1) === note ? notes : [...notes.filter((one) => one !== note), note];
};
