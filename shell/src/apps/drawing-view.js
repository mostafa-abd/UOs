/**
 * What is seen of the picture in Drawing. The canvas is only as large as the window, whatever the
 * size of the picture, and only the part that changed is painted again, at most once for each frame.
 * An empty box over it has the size of the picture, so the usual scroll bars and gestures work.
 */
import { $ } from '../core/dom.js';
import { inside, together } from '../core/drawing.js';
import { makeSheet, settleInk } from '../core/drawing-picture.js';

const MARGIN = 28;
export const zooms = [0.05, 0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4, 6, 8, 12, 16, 24, 32];

export const view = {
  picture: null,
  /** Points of the page for one dot of the picture. */
  zoom: 1,
  /** Shows all of the picture as soon as its window has a size. */
  isNew: false,
  /** Dots between two lines of the grid, or 0. */
  grid: 0,
  /** What is being drawn, see `paint` in drawing-picture.js. */
  live: null,
  /** Paints what does not belong to the picture, such as the frame around what is chosen. */
  paintAbove: () => {},
  whenZoomed: () => {},
};

const canvas = globalThis.document?.createElement('canvas');
let ink = null;
let scratch = null;
let room = null;
let watcher = null;
/** The part that has to be painted again: null for nothing, or "all". */
let dirty = null;
let waiting = 0;
const density = () => Math.max(1, devicePixelRatio || 1);

/* ---------- Places ---------- */

/** Where the picture begins, in points from the corner of the room. */
function origin() {
  const { picture, zoom } = view;
  const at = (all, side, scrolled) =>
    Math.round(Math.max(MARGIN, (all - side * zoom) / 2) - scrolled);
  return [
    at(room.clientWidth, picture.width, room.scrollLeft),
    at(room.clientHeight, picture.height, room.scrollTop),
  ];
}

/** The place in the picture below a pointer. It can be outside of it. */
export function placeAt({ clientX, clientY }) {
  const box = room.getBoundingClientRect();
  const [left, top] = origin();
  return [(clientX - box.left - left) / view.zoom, (clientY - box.top - top) / view.zoom];
}

/** The other way: a place of the picture in points of the room. */
export function pointOf([x, y]) {
  const [left, top] = origin();
  return [left + x * view.zoom, top + y * view.zoom];
}

/* ---------- Painting ---------- */

let checks = null;
function checker() {
  if (checks) return checks;
  const { canvas: tile, ink: on } = makeSheet(16, 16);
  on.fillStyle = '#ffffff';
  on.fillRect(0, 0, 16, 16);
  on.fillStyle = '#dcdde1';
  on.fillRect(0, 0, 8, 8);
  on.fillRect(8, 8, 8, 8);
  return (checks = ink.createPattern(tile, 'repeat'));
}

function paintGrid(area, scale, [left, top]) {
  const { grid, picture, zoom } = view;
  // Lines that are closer would only be gray.
  const step = grid && grid * zoom >= 5 ? grid : 0;
  if (!step) return;
  ink.beginPath();
  const line = (at) => Math.round(at) + 0.5;
  const [x1, y1, x2, y2] = [area[0], area[1], area[0] + area[2], area[1] + area[3]];
  const edge = [left + picture.width * scale, top + picture.height * scale];
  const first = (from, begin) => Math.max(1, Math.floor((from - begin) / scale / step)) * step;
  for (let x = first(x1, left); x < picture.width && left + x * scale <= x2; x += step) {
    ink.moveTo(line(left + x * scale), Math.max(y1, top));
    ink.lineTo(line(left + x * scale), Math.min(y2, edge[1]));
  }
  for (let y = first(y1, top); y < picture.height && top + y * scale <= y2; y += step) {
    ink.moveTo(Math.max(x1, left), line(top + y * scale));
    ink.lineTo(Math.min(x2, edge[0]), line(top + y * scale));
  }
  ink.strokeStyle = '#5a7fb866';
  ink.lineWidth = 1;
  ink.stroke();
}

function paint() {
  waiting = 0;
  const { picture, zoom, live } = view;
  if (!picture || !room?.isConnected || !dirty || !scratch) return;
  const scale = zoom * density();
  const [left, top] = origin().map((side) => Math.round(side * density()));
  let area = [0, 0, canvas.width, canvas.height];
  if (dirty !== 'all') {
    // One dot more on each side, because the edge of a dot can be between two of the screen.
    const [x, y, wide, high] = dirty;
    const from = [Math.floor(left + x * scale) - 2, Math.floor(top + y * scale) - 2];
    const to = [Math.ceil(left + (x + wide) * scale) + 2, Math.ceil(top + (y + high) * scale) + 2];
    area = inside([...from, to[0] - from[0], to[1] - from[1]], canvas.width, canvas.height);
  }
  dirty = null;
  if (!area) return;
  ink.save();
  ink.beginPath();
  ink.rect(...area);
  ink.clip();
  ink.clearRect(...area);
  if (!picture.paper) {
    ink.fillStyle = checker();
    ink.fillRect(left, top, picture.width * scale, picture.height * scale);
  }
  ink.save();
  ink.setTransform(scale, 0, 0, scale, left, top);
  // Every dot is a clear square as soon as it is larger than one of the screen.
  ink.imageSmoothingEnabled = scale < 2 && scale !== 1;
  picture.paint(ink, live, scratch, area);
  ink.restore();
  paintGrid(area, scale, [left, top]);
  view.paintAbove(ink, ([x, y]) => [left + x * scale, top + y * scale], density());
  ink.restore();
  if (live) settleInk(ink);
}

/** Paints a part again with the next frame, or everything. */
export function refresh(part = 'all') {
  if (!part) return;
  dirty = part === 'all' || dirty === 'all' ? 'all' : together(dirty, part);
  waiting ||= requestAnimationFrame(paint);
}

/* ---------- The room ---------- */

function fit() {
  const [width, height] = [room.clientWidth, room.clientHeight].map((side) =>
    Math.round(side * density()),
  );
  if (!scratch || canvas.width !== width || canvas.height !== height) {
    Object.assign(canvas, { width, height });
    scratch = makeSheet(Math.max(1, width), Math.max(1, height));
    Object.assign(canvas.style, {
      width: `${room.clientWidth}px`,
      height: `${room.clientHeight}px`,
    });
  }
  if (view.isNew && width) {
    view.isNew = false;
    showWhole();
  }
  // At once, or the window would be empty for a frame while its size changes.
  dirty = 'all';
  cancelAnimationFrame(waiting);
  paint();
}

/** The size of the box that gives the room its scroll bars. */
export const boxStyle = () =>
  ['width', 'height']
    .map((side) => `${side}: ${Math.round(view.picture[side] * view.zoom + 2 * MARGIN)}px;`)
    .join(' ');
const setBox = () => $('.draw-size', room).setAttribute('style', boxStyle());

/** Called after each drawing of the window. The canvas is no part of its markup. */
export function attach(element) {
  const found = $('.draw-room', element);
  if (!found) return;
  if (room !== found) {
    watcher?.disconnect();
    room = found;
    canvas.dataset.extra = 'picture';
    canvas.setAttribute('role', 'img');
    canvas.setAttribute('aria-label', 'Your drawing');
    ink = canvas.getContext('2d', { willReadFrequently: true });
    room.before(canvas);
    room.addEventListener('scroll', () => refresh());
    watcher = new ResizeObserver(fit);
    watcher.observe(room);
  }
}

/** Lets go of the memory when the window is closed. */
export function detach() {
  watcher?.disconnect();
  cancelAnimationFrame(waiting);
  Object.assign(canvas, { width: 0, height: 0 });
  Object.assign(view, { picture: null, live: null });
  [room, watcher, scratch, checks, waiting, dirty] = [null, null, null, null, 0, null];
}

export const theRoom = () => room;

/** Another zoom. The place below `point` stays where it is, or the middle does. */
export function setZoom(zoom, point = null) {
  const next = Math.max(zooms[0], Math.min(zooms.at(-1), zoom));
  if (!room || next === view.zoom) return;
  const box = room.getBoundingClientRect();
  const at = point ?? {
    clientX: box.left + room.clientWidth / 2,
    clientY: box.top + room.clientHeight / 2,
  };
  const place = placeAt(at);
  view.zoom = next;
  setBox();
  const [x, y] = pointOf(place);
  room.scrollLeft += x - (at.clientX - box.left);
  room.scrollTop += y - (at.clientY - box.top);
  refresh();
  view.whenZoomed();
}

export function stepZoom(step, point) {
  const next =
    step > 0
      ? zooms.find((one) => one > view.zoom * 1.01)
      : zooms.findLast((one) => one < view.zoom * 0.99);
  if (next) setZoom(next, point);
}

/** The zoom with which all of the picture can be seen. A small one is not made larger. */
export function wholeZoom() {
  if (!room?.clientWidth) return 1;
  const { width, height } = view.picture;
  return Math.min(
    1,
    (room.clientWidth - 2 * MARGIN) / width,
    (room.clientHeight - 2 * MARGIN) / height,
  );
}

/** For a picture that was just opened, or has another size now. */
export function showWhole() {
  view.zoom = Math.max(zooms[0], wholeZoom());
  if (!room) return;
  setBox();
  refresh();
  view.whenZoomed();
}
