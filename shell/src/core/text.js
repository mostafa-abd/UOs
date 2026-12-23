/** What the Text Editor does with text, without a page: line ends, counting, finding, undo. */

/* ---------- The way a file is written ---------- */

const MARK = '\ufeff';
const ends = { LF: '\n', CRLF: '\r\n', CR: '\r' };

/**
 * A text field knows one kind of line end only, so the kind of the file is kept next to the
 * text. `mixed` says that a file has more than one kind. It can only be saved with one of them.
 */
export function readText(raw) {
  const hasMark = raw.startsWith(MARK);
  const text = hasMark ? raw.slice(1) : raw;
  if (!text.includes('\r')) return { text, end: 'LF', hasMark, mixed: false };
  const count = { LF: 0, CRLF: 0, CR: 0 };
  for (const [found] of text.matchAll(/\r\n|\r|\n/g))
    count[found === '\n' ? 'LF' : found === '\r' ? 'CR' : 'CRLF']++;
  const end = Object.keys(count).reduce((most, kind) => (count[kind] > count[most] ? kind : most));
  const mixed = Object.values(count).filter(Boolean).length > 1;
  return { text: text.replace(/\r\n?/g, '\n'), end, hasMark, mixed };
}

/** The other way round: exactly what is written into the file. */
export const writeText = (text, { end, hasMark }) =>
  (hasMark ? MARK : '') + (end === 'LF' ? text : text.replaceAll('\n', ends[end]));

export function count(text) {
  let lines = 1;
  for (let at = text.indexOf('\n'); at >= 0; at = text.indexOf('\n', at + 1)) lines++;
  let words = 0;
  for (const word = /\S+/g; word.test(text);) words++;
  return { lines, words };
}

/* ---------- Finding ---------- */

/** The places of all matches: [from, to, from, to, …]. */
export function findAll(text, wanted, matchCase = false) {
  const places = [];
  if (!wanted) return places;
  // The text is searched as it is written. Nothing in it is a pattern.
  const pattern = wanted.replace(/[\\^$.*+?()[\]{}|/]/g, '\\$&');
  for (const { index, 0: found } of text.matchAll(new RegExp(pattern, matchCase ? 'gu' : 'giu')))
    places.push(index, index + found.length);
  return places;
}

/** The number of the match that comes after a place in the text, or before it. */
export function nextMatch(places, at, step = 1) {
  const total = places.length / 2;
  if (!total) return -1;
  // The first match that begins at this place or after it.
  let [low, high] = [0, total];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (places[middle * 2] < at) low = middle + 1;
    else high = middle;
  }
  return (step > 0 ? low : low - 1 + total) % total;
}

export function replaceAll(text, places, by) {
  const parts = [];
  let last = 0;
  for (let i = 0; i < places.length; i += 2) {
    parts.push(text.slice(last, places[i]), by);
    last = places[i + 1];
  }
  parts.push(text.slice(last));
  return parts.join('');
}

/* ---------- Undo ---------- */

const STEP = 4096;

/** How many characters two texts have in common, from the start or from the end. */
function common(a, b, most, fromEnd) {
  const piece = (text, from, to) =>
    fromEnd ? text.slice(text.length - to, text.length - from) : text.slice(from, to);
  let same = 0;
  // Whole pieces are compared at once, which is much faster than each character.
  while (same + STEP <= most && piece(a, same, same + STEP) === piece(b, same, same + STEP))
    same += STEP;
  while (same < most && piece(a, same, same + 1) === piece(b, same, same + 1)) same++;
  return same;
}

/** The one place where two texts differ: { at, cut, put }, or null. */
export function difference(before, after) {
  if (before === after) return null;
  const most = Math.min(before.length, after.length);
  let at = common(before, after, most, false);
  let end = common(before, after, most - at, true);
  // Half of an emoji is no character, so both ends stay outside of a pair.
  const isLow = (text, i) => (text.charCodeAt(i) & 0xfc00) === 0xdc00;
  if (at && (isLow(before, at) || isLow(after, at))) at--;
  if (end && (isLow(before, before.length - end) || isLow(after, after.length - end))) end--;
  return {
    at,
    cut: before.slice(at, before.length - end),
    put: after.slice(at, after.length - end),
  };
}

const apply = (text, { at, cut, put }) => text.slice(0, at) + put + text.slice(at + cut.length);
const turned = ({ at, cut, put }) => ({ at, cut: put, put: cut });

/** Letters that are typed or deleted one after the other within this time are one step. */
const PAUSE = 1200;
/** In characters. A long day of writing does not fill the memory. */
const MOST = 20_000_000;

/**
 * The history of one document. The text field has its own, but that one ends with every change
 * that the program makes, and when another document is shown.
 */
export class History {
  #done = [];
  #undone = [];
  #size = 0;
  #last = -Infinity;

  get canUndo() {
    return this.#done.length > 0;
  }
  get canRedo() {
    return this.#undone.length > 0;
  }

  /** Remembers a change. `alone` keeps it a step of its own. */
  add(change, { time = Date.now(), alone = false } = {}) {
    if (!change) return;
    this.#undone = [];
    const before = this.#done.at(-1);
    const joined = !alone && time - this.#last < PAUSE && before && join(before, change);
    if (joined) this.#done[this.#done.length - 1] = joined;
    else this.#done.push(change);
    this.#last = alone ? -Infinity : time;
    this.#size += change.cut.length + change.put.length;
    while (this.#size > MOST && this.#done.length > 1) {
      const { cut, put } = this.#done.shift();
      this.#size -= cut.length + put.length;
    }
  }

  /** Returns { text, from, to }, where the last two are what to select, or null. */
  undo(text) {
    return this.#step(text, this.#done, this.#undone, turned);
  }
  redo(text) {
    return this.#step(text, this.#undone, this.#done, (change) => change);
  }

  #step(text, from, to, way) {
    const change = from.pop();
    if (!change) return null;
    to.push(change);
    this.#last = -Infinity;
    const now = way(change);
    return { text: apply(text, now), from: now.at, to: now.at + now.put.length };
  }
}

/** Two changes as one, when they are typing or deleting that goes on. A new line ends a step. */
function join(a, b) {
  if (b.put.includes('\n') || a.put.endsWith('\n')) return null;
  const { at, cut, put } = a;
  if (b.put.length <= 2 && !b.cut && b.at === at + put.length && put)
    return { at, cut, put: put + b.put };
  if (b.put || put) return null;
  if (b.at + b.cut.length === at) return { at: b.at, cut: b.cut + cut, put };
  return b.at === at ? { at, cut: cut + b.cut, put } : null;
}

/* ---------- Names ---------- */

/** A name without an end gets one, so that every computer knows what the file is. */
export const withEnd = (name) => (/.\.[^.\s]+$/.test(name) ? name : `${name}.txt`);
