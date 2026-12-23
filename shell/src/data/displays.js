/** What can be chosen for a display. A look is { width, height, refresh, scale }. */
const SCALES = [100, 125, 150, 175, 200];
/** The desktop needs so much room, or its windows do not fit. */
const ROOM = { width: 800, height: 480 };

const fits = ({ width, height }, scale) =>
  width / (scale / 100) >= ROOM.width && height / (scale / 100) >= ROOM.height;

export const scalesFor = (look) =>
  SCALES.filter((scale) => scale === 100 || scale === look.scale || fits(look, scale));

/** The largest first. What is too small for the desktop is left out, unless it is in use. */
export const sizesFor = (sizes, look) =>
  sizes
    .filter(
      ([width, height]) =>
        fits({ width, height }, 100) || (width === look.width && height === look.height),
    )
    .toSorted(([a, b], [c, d]) => c * d - a * b || c - a);

export const ratesFor = (sizes, { width, height }) =>
  (sizes.find(([w, h]) => w === width && h === height)?.[2] ?? []).toSorted((a, b) => b - a);

/** 59940 is "59.94 Hz". */
export const rateName = (refresh) =>
  refresh ? `${Number((refresh / 1000).toFixed(2))} Hz` : 'Automatic';

/** Another resolution, such as "1920x1080", with a rate and a scale that work with it. */
export function withSize(look, sizes, size) {
  const [width, height] = size.split('x').map(Number);
  const rates = ratesFor(sizes, { width, height });
  const refresh = rates.includes(look.refresh) ? look.refresh : (rates[0] ?? look.refresh);
  const next = { ...look, width, height, refresh };
  while (next.scale > 100 && !fits(next, next.scale)) next.scale -= 25;
  return next;
}
