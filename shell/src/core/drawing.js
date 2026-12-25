/**
 * The counting behind Drawing, without a page: strokes that follow the pen, steps back that only
 * keep the squares that changed, filling, and lines along a ruler. A place is [x, y], a part of
 * the picture is [x, y, width, height], and both are in dots of the picture.
 */

/** The side of the squares that a step back is made of. */
export const TILE = 128;

const limit = (value, least, most) => Math.max(least, Math.min(most, value));

/* ---------- Parts of the picture ---------- */

/** The whole dots around some places, with `more` dots on each side. Null without places. */
export function around(points, more = 0) {
  if (!points.length) return null;
  const [xs, ys] = [0, 1].map((side) => points.map((point) => point[side]));
  const [left, top] = [Math.min(...xs), Math.min(...ys)].map((side) => Math.floor(side - more));
  const [right, bottom] = [Math.max(...xs), Math.max(...ys)].map((side) => Math.ceil(side + more));
  return [left, top, right - left, bottom - top];
}

/** The part that holds both. Either can be null. */
export function together(one, other) {
  if (!one || !other) return one ?? other;
  const [left, top] = [Math.min(one[0], other[0]), Math.min(one[1], other[1])];
  const right = Math.max(one[0] + one[2], other[0] + other[2]);
  const bottom = Math.max(one[1] + one[3], other[1] + other[3]);
  return [left, top, right - left, bottom - top];
}

/** What of a part is inside of a picture, or null. */
export function inside(part, width, height) {
  if (!part) return null;
  const [left, top] = [Math.max(0, part[0]), Math.max(0, part[1])];
  const right = Math.min(width, part[0] + part[2]);
  const bottom = Math.min(height, part[1] + part[3]);
  return right > left && bottom > top ? [left, top, right - left, bottom - top] : null;
}

/** The squares that a part touches: [{ at, area }]. `at` is the number of the square. */
export function tilesIn(part, width, height) {
  const found = inside(part, width, height);
  if (!found) return [];
  const columns = Math.ceil(width / TILE);
  const tiles = [];
  const [first, last] = [Math.floor(found[0] / TILE), Math.floor((found[0] + found[2] - 1) / TILE)];
  const end = Math.floor((found[1] + found[3] - 1) / TILE);
  for (let row = Math.floor(found[1] / TILE); row <= end; row++)
    for (let column = first; column <= last; column++)
      tiles.push({
        at: row * columns + column,
        area: areaOf(row * columns + column, width, height),
      });
  return tiles;
}

export function areaOf(at, width, height) {
  const columns = Math.ceil(width / TILE);
  const [left, top] = [(at % columns) * TILE, Math.floor(at / columns) * TILE];
  return [left, top, Math.min(TILE, width - left), Math.min(TILE, height - top)];
}

/**
 * Dots as pairs of how often and which color. A drawing is mostly one color after the other, so
 * this is far smaller. Where it is not, such as in a photo, the dots stay as they are.
 */
export function pack(dots) {
  const pairs = new Uint32Array(dots.length);
  let size = 0;
  for (let at = 0; at < dots.length;) {
    if (size + 2 > dots.length) return { dots: dots.slice() };
    const color = dots[at];
    let end = at + 1;
    while (end < dots.length && dots[end] === color) end++;
    pairs[size++] = end - at;
    pairs[size++] = color;
    at = end;
  }
  return { pairs: pairs.slice(0, size) };
}

export function unpack({ dots, pairs }, length) {
  if (dots) return dots;
  const all = new Uint32Array(length);
  for (let at = 0, to = 0; at < pairs.length; at += 2) {
    all.fill(pairs[at + 1], to, to + pairs[at]);
    to += pairs[at];
  }
  return all;
}

export const sizeOf = ({ dots, pairs }) => (dots ?? pairs).byteLength;

/* ---------- Steps back ---------- */

/** Steps with a `bytes` each. The oldest ones go when all together are too large, but never the last. */
export class Past {
  done = [];
  undone = [];
  last = 0;
  /** Stands for the picture before the oldest step that is still there. */
  first = 0;

  constructor(most) {
    this.most = most;
  }
  /** The same number means the same picture, also after going back and forth. */
  get mark() {
    return this.done.at(-1)?.mark ?? this.first;
  }
  add(step) {
    step.mark = ++this.last;
    this.done.push(step);
    this.undone = [];
    this.tidy();
  }
  tidy() {
    let bytes = [...this.done, ...this.undone].reduce((sum, step) => sum + step.bytes, 0);
    while (bytes > this.most && this.done.length > 1) {
      const [old] = this.done.splice(0, 1);
      bytes -= old.bytes;
      this.first = old.mark;
    }
  }
  /** `swap(step)` puts back what the step has, and returns the step that leads the other way. */
  go(isBack, swap) {
    const [from, to] = isBack ? [this.done, this.undone] : [this.undone, this.done];
    const step = from.pop();
    if (!step) return null;
    const other = Object.assign(swap(step), { mark: step.mark });
    to.push(other);
    return other;
  }
  get canUndo() {
    return this.done.length > 0;
  }
  get canRedo() {
    return this.undone.length > 0;
  }
}

const MEGABYTE = 1 << 20;
/** What a computer with so many gigabytes gives: bytes for the steps back, and dots of all layers. */
export function roomFor(memory = 4) {
  if (memory <= 2) return { past: 48 * MEGABYTE, dots: 24_000_000 };
  if (memory <= 4) return { past: 96 * MEGABYTE, dots: 48_000_000 };
  return { past: 200 * MEGABYTE, dots: 96_000_000 };
}
export const MOST_LAYERS = 8;
/** The longest side, and the most dots, that one picture can have. */
export const LONGEST = 12_000;
export const MOST_DOTS = 50_000_000;

/** How many layers a picture of this size can have. Two are always possible. */
export const layersFor = (width, height, { dots }) =>
  limit(Math.floor(dots / (width * height)), 2, MOST_LAYERS);

/** Says why a picture cannot have this size, or returns ''. */
export function whyNoSize(width, height) {
  if (![width, height].every((side) => Number.isInteger(side) && side > 0))
    return 'Both sides need a whole number.';
  if (Math.max(width, height) > LONGEST) return 'No side can be longer than 12,000 dots.';
  return width * height > MOST_DOTS ? 'The picture would have more than 50 million dots.' : '';
}

/* ---------- Strokes ---------- */

const middle = (one, other) => one.map((value, at) => (value + other[at]) / 2);

/**
 * Turns the places of a pen into small steps along a smooth line. A place is [x, y, pressure].
 * Between two middles the line bends around the place that was there, so it has no corners.
 */
export class Stroke {
  last = [];
  /** How far the next step is away. */
  rest = 0;

  constructor(gap) {
    this.gap = gap;
  }

  /** The new steps after another place: [[x, y, pressure], …]. */
  add(place) {
    const { last } = this;
    if (last.length && last.at(-1)[0] === place[0] && last.at(-1)[1] === place[1]) {
      last.at(-1)[2] = Math.max(last.at(-1)[2], place[2]);
      return [];
    }
    last.push([...place]);
    if (last.length === 1) {
      this.rest = this.gap;
      this.from = last[0];
      return [[...place]];
    }
    if (last.length === 2) return this.walk(this.from, this.from, middle(...last));
    const [, bend, next] = last.splice(0, 3, ...last.slice(1));
    return this.walk(this.from, bend, middle(bend, next));
  }

  /** The way from the last middle to where the pen left. */
  end() {
    const { last } = this;
    return last.length > 1 ? this.walk(this.from, last.at(-1), last.at(-1)) : [];
  }

  walk(from, bend, to) {
    this.from = to;
    const length =
      Math.hypot(bend[0] - from[0], bend[1] - from[1]) +
      Math.hypot(to[0] - bend[0], to[1] - bend[1]);
    const parts = Math.max(1, Math.ceil(length / Math.min(2, this.gap)));
    const steps = [];
    let before = from;
    for (let part = 1; part <= parts; part++) {
      const [t, u] = [part / parts, 1 - part / parts];
      const now = from.map((_, at) => u * u * from[at] + 2 * u * t * bend[at] + t * t * to[at]);
      const way = Math.hypot(now[0] - before[0], now[1] - before[1]);
      let gone = 0;
      while (this.rest <= way - gone && way > 0) {
        gone += this.rest;
        steps.push(before.map((value, at) => value + ((now[at] - value) * gone) / way));
        this.rest = this.gap;
      }
      this.rest -= way - gone;
      before = now;
    }
    return steps;
  }
}

/** A light touch gives a thin line, and a mouse always the full one. */
export const widthAt = (size, pressure, usesPressure) =>
  usesPressure ? Math.max(1, size * (0.15 + 0.85 * limit(pressure, 0, 1) ** 0.8)) : size;

/** The rows of a round pencil without half dots: [[x, y, width], …] around the dot at 0, 0. */
export function roundDots(size) {
  const whole = Math.max(1, Math.round(size));
  const half = whole / 2;
  const start = -Math.floor(whole / 2);
  const rows = [];
  for (let row = 0; row < whole; row++) {
    const y = row + 0.5 - half;
    // A pencil of one, two or three dots is a square, or it would look like a plus.
    const reach = whole < 4 ? half : Math.sqrt(Math.max(0, half * half - y * y));
    const from = Math.round(half - reach);
    const wide = whole - 2 * from;
    if (wide > 0) rows.push([start + from, start + row, wide]);
  }
  return rows;
}

/** Every dot between two dots, without the first one. */
export function dotsBetween([x1, y1], [x2, y2]) {
  const steps = Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1));
  return Array.from({ length: steps }, (_, at) => [
    Math.round(x1 + ((x2 - x1) * (at + 1)) / steps),
    Math.round(y1 + ((y2 - y1) * (at + 1)) / steps),
  ]);
}

/* ---------- Straight lines ---------- */

const EIGHTH = Math.PI / 4;

/** The end of a line that goes straight across, up or exactly between. */
export function straight([x1, y1], [x2, y2]) {
  const angle = Math.round(Math.atan2(y2 - y1, x2 - x1) / EIGHTH) * EIGHTH;
  const length = (x2 - x1) * Math.cos(angle) + (y2 - y1) * Math.sin(angle);
  return [x1 + length * Math.cos(angle), y1 + length * Math.sin(angle)];
}

/** Both sides get the longer one, for a square or a circle. */
export function even([x1, y1], [x2, y2]) {
  const side = Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1));
  return [x1 + side * (x2 < x1 ? -1 : 1), y1 + side * (y2 < y1 ? -1 : 1)];
}

/** How far a place is from a ruler { x, y, angle }, and the place on its edge. */
export function onRuler({ x, y, angle }, [px, py]) {
  const [cosine, sine] = [Math.cos(angle), Math.sin(angle)];
  const along = (px - x) * cosine + (py - y) * sine;
  const away = (py - y) * cosine - (px - x) * sine;
  return { away, along, place: [x + along * cosine, y + along * sine] };
}

/** An angle in whole degrees that stays at 0, 45 and 90 for a moment. */
export function steadyAngle(angle) {
  const degrees = Math.round((angle * 180) / Math.PI);
  const near = Math.round(degrees / 45) * 45;
  return ((Math.abs(degrees - near) <= 2 ? near : degrees) * Math.PI) / 180;
}

/* ---------- Shapes ---------- */

/** The part between two corners, whichever was first. */
export const between = ([x1, y1], [x2, y2]) => [
  Math.min(x1, x2),
  Math.min(y1, y2),
  Math.abs(x2 - x1),
  Math.abs(y2 - y1),
];

/** A part after one of its corners or sides was moved. With `keeps` it stays as wide as it is high. */
export function dragPart([left, top, width, height], handle, [x, y], keeps = false) {
  let [right, bottom] = [left + width, top + height];
  const ratio = width / height;
  if (handle.includes('w')) left = Math.min(left + x, right - 1);
  if (handle.includes('e')) right = Math.max(right + x, left + 1);
  if (handle.includes('n')) top = Math.min(top + y, bottom - 1);
  if (handle.includes('s')) bottom = Math.max(bottom + y, top + 1);
  if (keeps && handle.length === 2) {
    const wide = Math.max(right - left, (bottom - top) * ratio);
    if (handle.includes('w')) left = right - wide;
    else right = left + wide;
    if (handle.includes('n')) top = bottom - wide / ratio;
    else bottom = top + wide / ratio;
  }
  return [left, top, right - left, bottom - top].map(Math.round);
}

/** Whether a place is inside of a line that closes itself. */
export function isWithin(points, [x, y]) {
  let isIn = false;
  for (let at = 0, before = points.length - 1; at < points.length; before = at++) {
    const [[x1, y1], [x2, y2]] = [points[at], points[before]];
    if (y1 > y !== y2 > y && x < ((x2 - x1) * (y - y1)) / (y2 - y1) + x1) isIn = !isIn;
  }
  return isIn;
}

/* ---------- Filling ---------- */

/**
 * The dots around a place that have nearly its color: { mask, part }. `colors` are the four bytes
 * of every dot as one number, and `tolerance` goes from 0 to 100. The mask has one byte for each dot.
 */
export function flood(colors, width, height, [x, y], tolerance) {
  const [startX, startY] = [Math.floor(x), Math.floor(y)];
  if (startX < 0 || startY < 0 || startX >= width || startY >= height) return null;
  const mask = new Uint8Array(width * height);
  const wanted = colors[startY * width + startX];
  const parts = [0, 8, 16, 24].map((shift) => (wanted >>> shift) & 255);
  const most = (tolerance / 100) * 255;
  // The same color comes again and again, so the answer for the last one is kept.
  let [known, answer] = [wanted, true];
  const fits = (at) => {
    const color = colors[at];
    if (color === known) return answer;
    known = color;
    const clear = Math.abs((color >>> 24) - parts[3]);
    // What cannot be seen has no color.
    const seen = Math.max(color >>> 24, parts[3]) / 255;
    let away = clear;
    for (let i = 0; i < 3; i++)
      away = Math.max(away, Math.abs(((color >>> (i * 8)) & 255) - parts[i]) * seen);
    return (answer = away <= most);
  };
  let [left, right, top, bottom] = [startX, startX, startY, startY];
  const waiting = [startY * width + startX];
  while (waiting.length) {
    const at = waiting.pop();
    if (mask[at] || !fits(at)) continue;
    const row = at - (at % width);
    let [from, to] = [at, at];
    while (from > row && !mask[from - 1] && fits(from - 1)) from--;
    while (to < row + width - 1 && !mask[to + 1] && fits(to + 1)) to++;
    mask.fill(1, from, to + 1);
    left = Math.min(left, from - row);
    right = Math.max(right, to - row);
    top = Math.min(top, row / width);
    bottom = Math.max(bottom, row / width);
    for (const next of [row - width, row + width]) {
      if (next < 0 || next >= mask.length) continue;
      let isOpen = false;
      for (let one = next + from - row; one <= next + to - row; one++) {
        const fit = !mask[one] && fits(one);
        if (fit && !isOpen) waiting.push(one);
        isOpen = fit;
      }
    }
  }
  return { mask, part: [left, top, right - left + 1, bottom - top + 1] };
}

/** The mask grows by one dot, below the soft edge of the lines around it. */
export function grow(mask, width, height, part) {
  const [left, top, wide, high] = inside(
    [part[0] - 1, part[1] - 1, part[2] + 2, part[3] + 2],
    width,
    height,
  );
  const next = mask.slice();
  for (let y = top; y < top + high; y++)
    for (let x = left; x < left + wide; x++) {
      const at = y * width + x;
      if (mask[at]) continue;
      next[at] =
        (x > 0 && mask[at - 1]) ||
        (x < width - 1 && mask[at + 1]) ||
        (y > 0 && mask[at - width]) ||
        (y < height - 1 && mask[at + width])
          ? 1
          : 0;
    }
  return { mask: next, part: [left, top, wide, high] };
}

/* ---------- Colors ---------- */

const two = (value) => Math.round(value).toString(16).padStart(2, '0');
export const hexOf = (red, green, blue) => `#${two(red)}${two(green)}${two(blue)}`;

/** "#abc", "abcdef" or "#ABCDEF" as "#abcdef", or null. */
export function readColor(text) {
  const [, digits] = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim()) ?? [];
  if (!digits) return null;
  return `#${digits.length === 3 ? digits.replace(/./g, '$&$&') : digits}`.toLowerCase();
}

export const partsOf = (color) => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));

/** Hue from 0 to 360, and how strong and how light a color is from 0 to 1. */
export function toHue(color) {
  const [red, green, blue] = partsOf(color).map((part) => part / 255);
  const most = Math.max(red, green, blue);
  const range = most - Math.min(red, green, blue);
  let hue = 0;
  if (range && most === red) hue = ((green - blue) / range + 6) % 6;
  else if (range && most === green) hue = (blue - red) / range + 2;
  else if (range) hue = (red - green) / range + 4;
  return [hue * 60, most ? range / most : 0, most];
}

export function fromHue(hue, strong, light) {
  const part = (shift) => {
    const place = (shift + hue / 60) % 6;
    return 255 * (light - light * strong * Math.max(0, Math.min(place, 4 - place, 1)));
  };
  return hexOf(part(5), part(3), part(1));
}
