/** The monitor in the menu bar: what it can show, and how a reading becomes a text and a line. */
import { formatBytes } from './home-files.js';

/**
 * `least` is the smallest top of a graph for what has no end of its own. Without it, a few bytes
 * would look like a lot. `reason` says why a computer does not have it.
 */
export const kinds = {
  processor: { name: 'Processor', symbol: 'chip' },
  memory: { name: 'Memory', symbol: 'memory' },
  graphics: { name: 'Graphics', symbol: 'graphics' },
  network: { name: 'Network speed', symbol: 'traffic', least: 100_000 },
  disk: { name: 'Disk speed', symbol: 'disk', least: 1_000_000 },
  temperature: {
    name: 'Temperature',
    symbol: 'thermometer',
    reason: 'This computer has no sensor for the processor that can be read.',
  },
  battery: {
    name: 'Battery power',
    symbol: 'power',
    least: 10,
    reason: 'This computer has no battery that tells its power.',
  },
};

export const styles = [
  ['number', 'Numbers'],
  ['bar', 'Bars'],
  ['graph', 'Graphs'],
  ['number bar', 'Numbers and bars'],
  ['number graph', 'Numbers and graphs'],
];

/** Every kind once, also after an update that brings a new one. */
export const orderOf = (saved) => {
  const all = Object.keys(kinds);
  const known = [...new Set(saved)].filter((kind) => all.includes(kind));
  return [...known, ...all.filter((kind) => !known.includes(kind))];
};

export function moveKind(order, kind, step) {
  const from = order.indexOf(kind);
  const to = Math.max(0, Math.min(order.length - 1, from + step));
  const next = order.filter((other) => other !== kind);
  next.splice(to, 0, kind);
  return next;
}

/** Why this computer cannot show something, or nothing. `sources` is null until it has answered. */
export const problemOf = (kind, sources) =>
  !sources || sources[kind] !== false ? '' : (sources[`${kind}Problem`] ?? kinds[kind].reason);

export const shownKinds = (order, shows, sources) =>
  orderOf(order).filter((kind) => shows.includes(kind) && !problemOf(kind, sources));

const speed = (bytes) => (bytes < 1000 ? '0 KB/s' : `${formatBytes(Math.round(bytes))}/s`);
const percent = (value) => `${Math.round(value)}%`;

/**
 * What a kind says: `lines` for the menu bar, `text` and `about` for the panel, and `values` for
 * the graph. It is null while nothing is known.
 */
export function reading(kind, news) {
  const now = news?.[kind];
  if (now == null) return null;
  const single = (text, value, about = '') => ({ lines: [text], text, about, values: [value] });
  switch (kind) {
    case 'memory':
      return single(
        percent((now.used / now.all) * 100),
        (now.used / now.all) * 100,
        `${formatBytes(now.used)} of ${formatBytes(now.all)}`,
      );
    case 'network':
      return {
        lines: [`↑ ${speed(now.up)}`, `↓ ${speed(now.down)}`],
        text: `↓ ${speed(now.down)}`,
        about: `↑ ${speed(now.up)}`,
        values: [now.down, now.up],
      };
    case 'disk':
      return {
        lines: [`R ${speed(now.read)}`, `W ${speed(now.written)}`],
        text: `Read ${speed(now.read)}`,
        about: `Written ${speed(now.written)}`,
        values: [now.read, now.written],
      };
    case 'temperature':
      return single(`${Math.round(now)}°`, now, 'Celsius, of the processor');
    case 'battery':
      return single(
        `${now.watts.toFixed(1)} W`,
        now.watts,
        now.charging ? 'Going into the battery' : 'Taken from the battery',
      );
    default:
      return single(percent(now), now);
  }
}

/** What fills a bar or a graph: 100 where there is an end, or the most that was seen. */
export function topOf(kind, readings) {
  const { least } = kinds[kind];
  if (!least) return 100;
  return Math.max(least, ...readings.flatMap(({ values }) => values));
}

/* ---------- What was before ---------- */

export const SPAN = 5 * 60_000;

/** Keeps the last minutes: [{ at, news }]. */
export const remember = (past, news, at) => [
  ...past.filter((one) => one.at > at - SPAN),
  { at, news },
];

/** The computer slept, or its screen was off. Nobody knows what was between. */
const PAUSE = 15_000;

/**
 * Lines through [time, value] points, as the path of an SVG. The box is `width` by `height` and
 * its right side is now. `isArea` closes each piece at the bottom.
 */
export function pathOf(points, { now, span, top, width, height, isArea }) {
  const pieces = [];
  let last = null;
  for (const [at, value] of points) {
    const x = width * (1 - (now - at) / span);
    const y = height * (1 - Math.min(1, Math.max(0, value / top)));
    if (last === null || at - last > PAUSE) pieces.push([]);
    pieces.at(-1).push([x.toFixed(1), y.toFixed(1)]);
    last = at;
  }
  return pieces
    .filter((piece) => piece.length > 1)
    .map((piece) => {
      const line = `M${piece.map((point) => point.join(' ')).join('L')}`;
      return isArea ? `${line}L${piece.at(-1)[0]} ${height}L${piece[0][0]} ${height}Z` : line;
    })
    .join('');
}

/** An invented computer, for the browser and the test app. */
export function sampleNews(at) {
  const wave = (speed, i = 0) => 0.5 + 0.5 * Math.sin(at / 1000 / speed + i) * Math.cos(at / 7300);
  return {
    processor: 8 + 40 * wave(4),
    memory: { used: 1.4e9 + 2e8 * wave(30), all: 4e9 },
    graphics: 3 + 20 * wave(6, 1),
    network: { down: 1.6e6 * wave(5, 2), up: 9e4 * wave(3, 1) },
    disk: { read: 4e6 * wave(7, 3) ** 3, written: 2e6 * wave(9) ** 2 },
    temperature: 44 + 9 * wave(20),
    battery: { watts: 6 + 5 * wave(8), charging: false },
    own: null,
  };
}
