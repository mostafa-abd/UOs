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

/** What each quality takes from the rates that a display has, the highest first. */
const rateFor = {
  best: (rates) => rates[0],
  balanced: (rates) => rates.find((rate) => rate <= 61_000) ?? rates.at(-1),
  // Below 47 pictures in a second, moving things are seen to jump.
  save: (rates) => rates.findLast((rate) => rate >= 47_000) ?? rates[0],
};

/** The look of a display for "best", "balanced" or "save". All use its real resolution. */
export function lookFor(quality, { sizes, best }, look) {
  const next = best ? withSize(look, sizes, best.join('x')) : look;
  const rates = ratesFor(sizes, next);
  return {
    ...next,
    refresh: rateFor[quality](rates) ?? next.refresh,
    // Nobody says before whether a display can vary its rate, so only the user turns that on.
    vrr: quality === 'best' && Boolean(look.vrr),
  };
}

const same = (a, b) =>
  ['width', 'height', 'refresh', 'scale', 'vrr'].every(
    (key) => (a[key] ?? false) === (b[key] ?? false),
  );

/** All looks for a quality, or null when nothing has to change. */
export function looksFor(quality, { displays, choice }) {
  const looks = { ...choice.looks };
  for (const display of displays)
    if (looks[display.name]) looks[display.name] = lookFor(quality, display, looks[display.name]);
  return Object.keys(looks).every((name) => same(looks[name], choice.looks[name])) ? null : looks;
}
