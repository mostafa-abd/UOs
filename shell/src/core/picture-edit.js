/**
 * What was changed on a picture: turned, cut out, lighter, marked. The picture itself stays as it
 * is until it is saved, so every step can be taken back. All places are in dots of the turned
 * picture. Only `draw` needs a page.
 */
import { drawStep } from './marks.js';

export const noChange = Object.freeze({
  ...{ turns: 0, flip: false, angle: 0, cut: null, look: 'none' },
  ...{ light: 0, contrast: 0, color: 0, warmth: 0, marks: Object.freeze([]) },
});
export const isChanged = (edit) => JSON.stringify(edit) !== JSON.stringify(noChange);

/** Filters, made of what a canvas can do by itself: name, filter, and a warmth of their own. */
export const looks = {
  none: ['Original', ''],
  vivid: ['Vivid', 'contrast(1.12) saturate(1.45)'],
  warm: ['Warm', 'contrast(1.04) saturate(1.2)', 0.45],
  cool: ['Cool', 'contrast(1.05) saturate(1.1)', -0.45],
  faded: ['Faded', 'contrast(0.82) brightness(1.1) saturate(0.75)'],
  mono: ['Mono', 'grayscale(1)'],
  silver: ['Silver', 'grayscale(1) contrast(0.88) brightness(1.12)'],
  noir: ['Noir', 'grayscale(1) contrast(1.5) brightness(0.92)'],
  sepia: ['Sepia', 'sepia(0.85) contrast(1.02)'],
};

export function filterOf({ light, contrast, color, look }) {
  const parts = [
    light && `brightness(${(1 + light * 0.6).toFixed(3)})`,
    contrast && `contrast(${(1 + contrast * 0.6).toFixed(3)})`,
    color && `saturate(${(1 + color).toFixed(3)})`,
    looks[look]?.[1],
  ];
  return parts.filter(Boolean).join(' ') || 'none';
}
const warmthOf = ({ warmth, look }) => Math.max(-1, Math.min(1, warmth + (looks[look]?.[2] ?? 0)));

/* ---------- Turning ---------- */

/** The sides of the picture after its turns. */
export const sidesOf = ({ width, height }, { turns }) =>
  turns % 2 ? [height, width] : [width, height];

/** All places move with the picture. */
function movePlaces(edit, move) {
  const marks = edit.marks.map((step) => ({ ...step, points: step.points.map(move) }));
  if (!edit.cut) return { ...edit, marks };
  const [x, y, width, height] = edit.cut;
  const [[a, b], [c, d]] = [move([x, y]), move([x + width, y + height])];
  const cut = [Math.min(a, c), Math.min(b, d), Math.abs(a - c), Math.abs(b - d)];
  return { ...edit, marks, cut };
}

export function turn(image, edit, isRight = true) {
  const [width, height] = sidesOf(image, edit);
  const moved = movePlaces(edit, ([x, y]) => (isRight ? [height - y, x] : [y, width - x]));
  return { ...moved, turns: (edit.turns + (isRight ? 1 : 3)) % 4 };
}

/** Like in a mirror, as it is seen now. */
export function mirror(image, edit, isUpright = false) {
  const [width, height] = sidesOf(image, edit);
  const moved = movePlaces(edit, ([x, y]) => (isUpright ? [x, height - y] : [width - x, y]));
  const turns = (4 - edit.turns + (isUpright ? 2 : 0)) % 4;
  return { ...moved, turns, flip: !edit.flip, angle: -edit.angle || 0 };
}

/** How much larger a picture gets, so that no corner is empty when it is turned a little. */
export function zoomFor(width, height, angle) {
  const turned = (Math.abs(angle) * Math.PI) / 180;
  const [sine, cosine] = [Math.sin(turned), Math.cos(turned)];
  return Math.max(cosine + (height / width) * sine, cosine + (width / height) * sine);
}

/* ---------- Cutting out ---------- */

const LEAST = 16;
const limit = (value, least, most) => Math.max(least, Math.min(most, value));

/** The largest part with these sides in the middle of another one. `ratio` is width : height. */
export function fitCut([left, top, width, height], ratio) {
  const wide = Math.min(width, height * ratio);
  const high = wide / ratio;
  return [left + (width - wide) / 2, top + (height - high) / 2, wide, high].map(Math.round);
}

/**
 * The part after one of its corners ("nw"), its sides ("e") or all of it ("move") was moved.
 * `all` is the size of the picture. With a ratio, the other side follows.
 */
export function dragCut([left, top, width, height], handle, [x, y], all, ratio = 0) {
  const [allWide, allHigh] = all;
  if (handle === 'move')
    return [
      Math.round(limit(left + x, 0, allWide - width)),
      Math.round(limit(top + y, 0, allHigh - height)),
      ...[width, height],
    ];
  let [right, bottom] = [left + width, top + height];
  if (handle.includes('w')) left = limit(left + x, 0, right - LEAST);
  if (handle.includes('e')) right = limit(right + x, left + LEAST, allWide);
  if (handle.includes('n')) top = limit(top + y, 0, bottom - LEAST);
  if (handle.includes('s')) bottom = limit(bottom + y, top + LEAST, allHigh);
  if (ratio) {
    let wide = right - left;
    let high = bottom - top;
    // The side that was moved leads. At a corner it is the longer way.
    if (handle === 'n' || handle === 's') wide = high * ratio;
    else if (handle === 'e' || handle === 'w') high = wide / ratio;
    else if (wide / ratio > high) high = wide / ratio;
    else wide = high * ratio;
    const roomWide = handle.includes('w') ? right : allWide - left;
    const roomHigh = handle.includes('n') ? bottom : allHigh - top;
    const smaller = Math.min(1, roomWide / wide, roomHigh / high);
    [wide, high] = [wide * smaller, high * smaller];
    if (handle.includes('w')) left = right - wide;
    if (handle.includes('n')) top = bottom - high;
    [right, bottom] = [left + wide, top + high];
  }
  return [left, top, right - left, bottom - top].map(Math.round);
}

/* ---------- Light ---------- */

/** What makes a flat or dark picture better, from its dots: { light, contrast, color }. */
export function better(dots) {
  const counts = new Uint32Array(256);
  let strong = 0;
  for (let at = 0; at < dots.length; at += 4) {
    const [red, green, blue] = [dots[at], dots[at + 1], dots[at + 2]];
    counts[Math.round(red * 0.299 + green * 0.587 + blue * 0.114)]++;
    strong += Math.max(red, green, blue) - Math.min(red, green, blue);
  }
  const all = dots.length / 4;
  const place = (part) => {
    let sum = 0;
    return counts.findIndex((count) => (sum += count) >= all * part);
  };
  const [dark, middle, bright] = [place(0.02), place(0.5), place(0.98)];
  const round = (value, most) => Number(limit(value, -most, most).toFixed(2));
  const range = Math.max(40, bright - dark);
  return {
    light: round(((118 - middle) / 255) * 0.7, 0.35),
    contrast: round(Math.max(0, 200 / range - 1) * 0.45, 0.35),
    color: strong / all < 12 ? 0 : round((46 - strong / all) / 160, 0.25),
  };
}

/* ---------- Steps back ---------- */

export class Past {
  states = [noChange];
  at = 0;

  get now() {
    return this.states[this.at];
  }
  add(edit) {
    if (JSON.stringify(edit) === JSON.stringify(this.now)) return;
    this.states = [...this.states.slice(0, this.at + 1), edit].slice(-100);
    this.at = this.states.length - 1;
  }
  go(step) {
    this.at = limit(this.at + step, 0, this.states.length - 1);
  }
  get canUndo() {
    return this.at > 0;
  }
  get canRedo() {
    return this.at < this.states.length - 1;
  }
}

/* ---------- Drawing ---------- */

/**
 * Draws a picture with its changes onto a canvas. `scale` is dots of the canvas for one dot of the
 * picture. Without `isCut` all of it is there, for the frame that is moved over it. `image` is a
 * picture, or { picture, width, height } with a smaller copy that stands for it.
 */
export function draw(canvas, image, edit, { scale = 1, isCut = true } = {}) {
  const [width, height] = sidesOf(image, edit);
  const [left, top, wide, high] = (isCut && edit.cut) || [0, 0, width, height];
  const size = [wide, high].map((side) => Math.max(1, Math.round(side * scale)));
  if (canvas.width !== size[0] || canvas.height !== size[1])
    Object.assign(canvas, { width: size[0], height: size[1] });
  const ink = canvas.getContext('2d');
  ink.setTransform(1, 0, 0, 1, 0, 0);
  ink.clearRect(0, 0, ...size);
  ink.save();
  ink.imageSmoothingQuality = 'high';
  ink.filter = filterOf(edit);
  ink.scale(scale, scale);
  ink.translate(width / 2 - left, height / 2 - top);
  ink.rotate((edit.angle * Math.PI) / 180);
  const zoom = zoomFor(width, height, edit.angle);
  ink.scale(zoom, zoom);
  ink.rotate((edit.turns * Math.PI) / 2);
  if (edit.flip) ink.scale(-1, 1);
  const { width: itsWidth, height: itsHeight } = image;
  ink.drawImage(image.picture ?? image, -itsWidth / 2, -itsHeight / 2, itsWidth, itsHeight);
  ink.restore();
  const warmth = warmthOf(edit);
  if (warmth) {
    ink.save();
    // Only where the picture is, not where one can look through it.
    ink.globalCompositeOperation = 'source-atop';
    ink.fillStyle = warmth > 0 ? '#ff8a00' : '#0a6cff';
    ink.globalAlpha = Math.abs(warmth) * 0.22;
    ink.fillRect(0, 0, ...size);
    ink.restore();
  }
  for (const step of edit.marks)
    drawStep(ink, scaleMark(step, [left, top], scale), [0, 0, ...size]);
}

/** A mark in dots of the canvas. */
export const scaleMark = (step, [left, top], scale) => ({
  ...step,
  unit: step.unit * scale,
  points: step.points.map(([x, y]) => [(x - left) * scale, (y - top) * scale]),
});
