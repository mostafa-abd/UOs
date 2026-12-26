/**
 * The tools of Drawing. A stroke or a shape is painted on a sheet of its own first, and comes into
 * its layer when the pen leaves. So a soft brush never gets darker than its opacity, and one stroke
 * is one step back.
 */
import { $ } from '../core/dom.js';
import {
  around,
  between,
  dotsBetween,
  dragPart,
  even,
  flood,
  grow,
  hexOf,
  inside,
  isWithin,
  onRuler,
  partsOf,
  roundDots,
  steadyAngle,
  straight,
  Stroke,
  tilesIn,
  together,
  widthAt,
} from '../core/drawing.js';
import { makeSheet, settleInk, turnSheet } from '../core/drawing-picture.js';
import { isRightToLeft } from '../core/lines.js';
import { arrowShape } from '../core/marks.js';
import { inkFont, spaceOf } from '../data/font-look.js';
import { placeAt, pointOf, refresh, theRoom, view } from './drawing-view.js';

/** Id → name, symbol and key. */
export const tools = {
  select: ['Select a rectangle', 'selectBox', 'S'],
  lasso: ['Select freely', 'lasso', 'J'],
  pencil: ['Pencil', 'pen', 'P'],
  brush: ['Brush', 'brush', 'B'],
  marker: ['Marker', 'marker', 'M'],
  eraser: ['Eraser', 'erase', 'E'],
  fill: ['Fill', 'bucket', 'F'],
  pick: ['Choose a color', 'dropper', 'I'],
  line: ['Line', 'slash', 'L'],
  arrow: ['Arrow', 'arrow', 'A'],
  curve: ['Curve', 'curve', 'C'],
  polygon: ['Polygon', 'polygon', 'G'],
  rect: ['Rectangle', 'box', 'R'],
  round: ['Rounded rectangle', 'roundBox', 'U'],
  oval: ['Oval', 'oval', 'O'],
  text: ['Text', 'letters', 'T'],
};
const SHAPES = ['line', 'arrow', 'curve', 'polygon', 'rect', 'round', 'oval'];
const CLOSED = ['polygon', 'rect', 'round', 'oval'];
export const isShape = (tool) => SHAPES.includes(tool);
export const isClosedShape = (tool) => CLOSED.includes(tool);
export const isChooser = (tool) => tool === 'select' || tool === 'lasso';
/** Tools with a size of their own. All shapes share one. */
export const sizeKind = (tool) => (isShape(tool) ? 'shape' : tool);

export const fonts = {
  sans: ['Plain', 'var(--font)'],
  serif: ['With serifs', 'Georgia, "Noto Serif", serif'],
  mono: ['Typewriter', 'var(--mono)'],
};

/** What the person works with. The picture is in `view`. */
export const desk = {
  tool: 'brush',
  /** The left and the right button of the mouse, and the line and the inside of a shape. */
  colors: ['#1d1d1f', '#ffffff'],
  size: { pencil: 1, brush: 10, marker: 26, eraser: 30, shape: 4, text: 32 },
  opacity: { brush: 100, marker: 55, eraser: 100, shape: 100, fill: 100, pencil: 100 },
  soft: { brush: 0, eraser: 0 },
  tolerance: 15,
  /** "line", "full" or "both" */
  inside: 'line',
  /** `own` is a font of the computer, which was chosen in the panel for fonts. */
  font: { family: 'sans', own: '', weight: 0, bold: false, italic: false, spacing: 0 },
  usesPressure: true,
  /** The part that is chosen: { part, points, float, step, layer }. */
  chosen: null,
  /** { x, y, angle } in dots of the picture, or null. */
  ruler: null,
};

/** Told by drawing.js: `changed()` after each step, `say(text)`, `draw()` for the window. */
let tell = { changed() {}, say() {}, draw() {} };
export const setListeners = (listeners) => (tell = listeners);

/* ---------- The sheet for what is being drawn ---------- */

let sheet = null;
function sheetFor({ width, height }) {
  if (sheet?.canvas.width !== width || sheet?.canvas.height !== height)
    sheet = makeSheet(width, height);
  return sheet;
}
export const dropSheet = () => (sheet = null);

/** How the sheet comes onto a layer. It is the same while drawing and at the end. */
function liveOf(tool, opacity) {
  const blend = { eraser: 'destination-out', marker: 'multiply' }[tool] ?? 'source-over';
  return {
    layer: view.picture.active,
    paint(ink) {
      ink.save();
      ink.globalAlpha *= opacity / 100;
      ink.globalCompositeOperation = blend;
      ink.drawImage(sheet.canvas, 0, 0);
      ink.restore();
    },
  };
}

/** Brings the sheet into the layer as one step, and makes it empty again. */
function settle(part, squares = null) {
  const { picture, live } = view;
  view.live = null;
  const found = inside(part, picture.width, picture.height);
  if (found && live) picture.edit(squares ? [...squares.values()] : [found], live.paint);
  if (part) sheet?.ink.clearRect(...part);
  refresh(part);
  if (found && live) tell.changed();
}
function drop(part) {
  view.live = null;
  if (part) sheet?.ink.clearRect(...part);
  refresh(part);
}

function mayDraw() {
  if (view.picture.layer.isShown) return true;
  tell.say('This layer is hidden. Show it, or choose another one.');
  return false;
}

/* ---------- Pencil, brush, marker and eraser ---------- */

/** A soft round spot in a color. */
function softSpot(size, soft, color) {
  const side = Math.ceil(size) + 2;
  const { canvas, ink } = makeSheet(side, side);
  const middle = side / 2;
  const light = ink.createRadialGradient(middle, middle, 0, middle, middle, size / 2);
  const hard = 1 - soft / 100;
  light.addColorStop(0, color);
  light.addColorStop(Math.min(0.98, hard * 0.9), color);
  // In steps like a bell, because a straight line down has an edge that can be seen.
  for (const [at, strong] of [
    [0.35, 0.72],
    [0.6, 0.32],
    [0.8, 0.1],
    [1, 0],
  ]) {
    const place = hard * 0.9 + (1 - hard * 0.9) * at;
    light.addColorStop(Math.min(1, place), `${color}${hexPart(strong)}`);
  }
  ink.fillStyle = light;
  ink.fillRect(0, 0, side, side);
  return canvas;
}
const hexPart = (value) =>
  Math.round(value * 255)
    .toString(16)
    .padStart(2, '0');
const FLOW = 0.3;

function startStroke(tool, color, place, event) {
  const { picture } = view;
  const { ink } = sheetFor(picture);
  const size = desk.size[tool];
  const soft = desk.soft[tool] ?? 0;
  const usesPressure = desk.usesPressure && event.pointerType === 'pen' && tool !== 'pencil';
  const pressure = (one) => (one.pointerType === 'pen' ? one.pressure || 0.01 : 1);
  const ruled = desk.ruler && isAtRuler(place);
  let hold = null;
  /** Along the ruler, or straight on with ⇧. */
  const held = (one) => {
    let at = placeAt(one);
    if (ruled) return onRuler(desk.ruler, at).place;
    if (one.shiftKey) {
      hold ??= last;
      at = straight(hold, at);
    } else hold = null;
    return at;
  };
  let all = null;
  let last = ruled ? onRuler(desk.ruler, place).place : place;
  view.live = liveOf(tool, desk.opacity[tool] ?? 100);
  ink.fillStyle = ink.strokeStyle = color;
  ink.lineCap = ink.lineJoin = 'round';

  /** A long line from corner to corner goes through few squares of the picture. */
  const squares = new Map();
  const add = (points, reach) => {
    const part = around(points, reach);
    for (const { at, area } of tilesIn(part, picture.width, picture.height)) squares.set(at, area);
    all = together(all, part);
    refresh(part);
  };

  let paint;
  let walk = null;
  if (tool === 'pencil') {
    const rows = roundDots(size);
    let dot = null;
    paint = ([x, y]) => {
      const now = [Math.floor(x), Math.floor(y)];
      const dots = dot ? dotsBetween(dot, now) : [now];
      for (const [left, top] of dots)
        for (const [dx, dy, wide] of rows) ink.fillRect(left + dx, top + dy, wide, 1);
      if (dots.length) add([dot ?? now, now], size / 2 + 2);
      dot = now;
    };
  } else if (tool === 'marker') {
    // A flat tip, held like a pen.
    const [dx, dy] = [size * 0.36, -size * 0.36];
    ink.lineWidth = Math.max(1, size * 0.16);
    walk = new Stroke(2);
    let before = null;
    paint = (steps) => {
      for (const [x, y] of steps) {
        const [a, b] = before ?? [x, y];
        ink.beginPath();
        ink.moveTo(a - dx, b - dy);
        ink.lineTo(a + dx, b + dy);
        ink.lineTo(x + dx, y + dy);
        ink.lineTo(x - dx, y - dy);
        ink.closePath();
        ink.fill();
        ink.stroke();
        add([before ?? [x, y], [x, y]], size / 2 + 3);
        before = [x, y];
      }
    };
  } else if (soft) {
    walk = new Stroke(Math.max(0.7, size * 0.09));
    const spot = softSpot(size, soft, tool === 'eraser' ? '#000000' : color);
    ink.globalAlpha = FLOW;
    paint = (steps, isEnd) => {
      for (const [x, y, strong] of steps) {
        const wide = widthAt(size, strong, usesPressure) * (spot.width / size);
        // One touch alone would hardly be seen.
        for (let times = isEnd ? 9 : 1; times; times--)
          ink.drawImage(spot, x - wide / 2, y - wide / 2, wide, wide);
        add([[x, y]], wide / 2 + 1);
      }
    };
  } else {
    walk = new Stroke(usesPressure ? Math.max(1, size / 12) : 2);
    let before = null;
    paint = (steps) => {
      for (const step of steps) {
        const [x, y, strong] = step;
        ink.lineWidth = widthAt(size, strong, usesPressure);
        ink.beginPath();
        ink.moveTo(...(before ?? [x, y]));
        ink.lineTo(x, y);
        ink.stroke();
        add([before ?? [x, y], [x, y]], ink.lineWidth / 2 + 2);
        before = [x, y];
      }
    };
  }

  let count = 0;
  const go = (one) => {
    const at = held(one);
    if (!walk) paint(at);
    else {
      const steps = walk.add([...at, pressure(one)]);
      count += steps.length;
      paint(steps);
    }
    last = at;
  };
  go(event);
  const first = [...last, pressure(event)];
  return {
    move(one) {
      // The pen tells more places than the screen shows frames.
      const parts = one.getCoalescedEvents?.() ?? [];
      for (const part of parts.length ? parts : [one]) go(part);
    },
    end() {
      if (walk) {
        const rest = walk.end();
        paint(rest);
        if (soft && count + rest.length === 1) paint([first], true);
      }
      ink.globalAlpha = 1;
      settle(all, squares);
    },
    cancel() {
      ink.globalAlpha = 1;
      drop(all);
    },
  };
}

/* ---------- Shapes ---------- */

const quad = (ink, points) => {
  ink.beginPath();
  points.forEach((point, at) => (at ? ink.lineTo(...point) : ink.moveTo(...point)));
};

/** Paints a shape between or through its points, in the line and the color from inside. */
function paintShape(ink, tool, points, [line, full]) {
  const { size, inside: way } = { size: desk.size.shape, inside: desk.inside };
  Object.assign(ink, { lineWidth: size, lineCap: 'round', lineJoin: 'round' });
  const [first, last] = [points[0], points.at(-1)];
  if (tool === 'arrow') {
    quad(ink, arrowShape(first, last, size / 4));
    ink.closePath();
    ink.fillStyle = line;
    return ink.fill();
  }
  const [x, y, wide, high] = between(first, last);
  if (tool === 'line') quad(ink, [first, last]);
  else if (tool === 'curve') {
    const [from, to, one = from, other = one] = points;
    ink.beginPath();
    ink.moveTo(...from);
    if (points.length === 2) ink.lineTo(...to);
    else ink.bezierCurveTo(...one, ...other, ...to);
  } else if (tool === 'polygon') quad(ink, points);
  else if (tool === 'oval') {
    ink.beginPath();
    ink.ellipse(x + wide / 2, y + high / 2, wide / 2, high / 2, 0, 0, 2 * Math.PI);
  } else {
    ink.beginPath();
    if (tool === 'rect') ink.rect(x, y, wide, high);
    else ink.roundRect(x, y, wide, high, Math.min(wide, high) * 0.2);
    ink.lineJoin = tool === 'rect' ? 'miter' : 'round';
  }
  if (isClosedShape(tool) && points.length > 1) {
    ink.closePath();
    if (way !== 'line') {
      ink.fillStyle = way === 'both' ? full : line;
      ink.fill();
    }
    if (way === 'full') return;
  }
  ink.strokeStyle = line;
  ink.stroke();
}

/** The shape that is not finished yet: { tool, points, colors, part }. */
let shape = null;

function showShape(points) {
  const { picture } = view;
  const { ink } = sheetFor(picture);
  view.live ??= liveOf(shape.tool, desk.opacity.shape);
  if (shape.part) ink.clearRect(...shape.part);
  ink.save();
  paintShape(ink, shape.tool, points, shape.colors);
  ink.restore();
  const part = around(points, desk.size.shape * 2 + 4);
  refresh(together(shape.part, part));
  shape.part = part;
}

function endShape() {
  const made = shape;
  shape = null;
  if (made?.part) settle(made.part);
}
function dropShape() {
  const made = shape;
  shape = null;
  if (made) drop(made.part);
  refresh();
}
export const isUnfinished = () => Boolean(shape);

const isNear = (one, other, most = 9) => {
  const [[a, b], [c, d]] = [pointOf(one), pointOf(other)];
  return Math.hypot(a - c, b - d) < most;
};

function startShape(tool, colors, place) {
  const along = (at) => (desk.ruler && isAtRuler(at) ? onRuler(desk.ruler, at).place : at);
  const next = (one) => {
    const at = placeAt(one);
    const from = shape.points[tool === 'polygon' ? shape.points.length - 1 : 0];
    if (!one.shiftKey) return tool === 'line' || tool === 'curve' ? along(at) : at;
    return isClosedShape(tool) && tool !== 'polygon' ? even(from, at) : straight(from, at);
  };

  if (tool === 'polygon' && shape) {
    const { points } = shape;
    if (points.length > 2 && isNear(place, points[0])) return void finishShape();
    shape.next = place;
    return {
      move: (one) => showShape([...shape.points, (shape.next = next(one))]),
      end() {
        if (!isNear(shape.next, shape.points.at(-1), 3)) shape.points.push(shape.next);
        showShape(shape.points);
      },
      cancel: dropShape,
    };
  }
  if (tool === 'curve' && shape) {
    // The line is there. Each more drag bends one of its ends.
    const { points } = shape;
    const bend = (one) => showShape([...points, one]);
    bend(place);
    shape.next = place;
    return {
      move: (one) => bend((shape.next = placeAt(one))),
      end() {
        points.push(shape.next);
        if (points.length > 3) endShape();
      },
      cancel: dropShape,
    };
  }
  shape = { tool, colors, points: [along(place)], part: null };
  let to = null;
  return {
    move: (one) => showShape([shape.points[0], (to = next(one))]),
    end() {
      if (!to || isNear(shape.points[0], to, 3)) {
        // A click alone is the first corner of a polygon, and nothing for the others.
        if (tool === 'polygon') return tell.say(HINTS.polygon);
        return dropShape();
      }
      shape.points.push(to);
      if (tool === 'polygon' || tool === 'curve') return tell.say(HINTS[tool]);
      endShape();
    },
    cancel: dropShape,
  };
}

export const HINTS = {
  select: 'Drag around an area. Then move it, or drag a corner',
  lasso: 'Draw around an area. Then move it',
  fill: 'Click an area to fill it',
  pick: 'Click a color in the picture',
  polygon: 'Click at each corner. Click the first one or press Enter to finish',
  curve: 'Now drag the line to curve it, up to two times. Press Enter to finish',
  text: 'Click where the text should begin',
  rect: 'Hold ⇧ for a square',
  round: 'Hold ⇧ for a square',
  oval: 'Hold ⇧ for a circle',
  line: 'Hold ⇧ for a straight line',
  arrow: 'Hold ⇧ for a straight arrow',
  brush: 'Hold ⇧ for a straight line',
  pencil: 'Hold ⇧ for a straight line',
  marker: 'Hold ⇧ for a straight line',
  eraser: 'Hold ⇧ for a straight line',
};

/** Return, a double click, or another tool. */
export function finishShape() {
  if (!shape) return false;
  const { tool, points } = shape;
  if (points.length < (tool === 'polygon' ? 3 : 2)) dropShape();
  else {
    showShape(points);
    endShape();
  }
  return true;
}

/* ---------- Filling and picking ---------- */

function fillAt(place, color) {
  const { picture } = view;
  const { width, height } = picture;
  // What is seen counts, so lines on another layer are an edge too.
  const { data } = picture.flat().ink.getImageData(0, 0, width, height);
  const found = flood(new Uint32Array(data.buffer), width, height, place, desk.tolerance);
  if (!found) return;
  // With no tolerance somebody works dot by dot.
  const { mask, part } = desk.tolerance ? grow(found.mask, width, height, found.part) : found;
  const [left, top, wide, high] = part;
  const dots = new ImageData(wide, high);
  const all = new Uint32Array(dots.data.buffer);
  const [red, green, blue] = partsOf(color);
  const value = ((255 << 24) | (blue << 16) | (green << 8) | red) >>> 0;
  for (let y = 0; y < high; y++)
    for (let x = 0; x < wide; x++)
      if (mask[(top + y) * width + left + x]) all[y * wide + x] = value;
  sheetFor(picture).ink.putImageData(dots, left, top);
  view.live = liveOf('fill', desk.opacity.fill);
  settle(part);
}

function pickAt(place, which) {
  const { picture } = view;
  const [x, y] = place;
  if (x < 0 || y < 0 || x >= picture.width || y >= picture.height) return;
  const [red, green, blue, seen] = picture.colorAt(place);
  if (!seen) return;
  desk.colors[which] = hexOf(red, green, blue);
  tell.draw();
}

/* ---------- Choosing a part ---------- */

const HANDLES = {
  nw: [0, 0],
  n: [0.5, 0],
  ne: [1, 0],
  e: [1, 0.5],
  se: [1, 1],
  s: [0.5, 1],
  sw: [0, 1],
  w: [0, 0.5],
};
const handlePlace = ([x, y, wide, high], id) => [
  x + wide * HANDLES[id][0],
  y + high * HANDLES[id][1],
];

const isInChosen = (place) => {
  const { part, points } = desk.chosen;
  if (points) return isWithin(points, place);
  const [x, y] = place;
  return x >= part[0] && y >= part[1] && x < part[0] + part[2] && y < part[1] + part[3];
};

export function handleAt(event) {
  if (!desk.chosen || !isChooser(desk.tool)) return '';
  const box = theRoom().getBoundingClientRect();
  const found = Object.keys(HANDLES).find((id) => {
    const [x, y] = pointOf(handlePlace(desk.chosen.part, id));
    return Math.hypot(x - (event.clientX - box.left), y - (event.clientY - box.top)) < 9;
  });
  return found ?? (isInChosen(placeAt(event)) ? 'move' : '');
}

const outline = (ink, points) => {
  quad(ink, points);
  ink.closePath();
};

/** A copy of what is chosen in the layer. */
function copyOf({ part, points }) {
  const [left, top, wide, high] = part;
  const made = makeSheet(wide, high);
  made.ink.drawImage(view.picture.layer.canvas, -left, -top);
  if (points) {
    made.ink.globalCompositeOperation = 'destination-in';
    made.ink.translate(-left, -top);
    outline(made.ink, points);
    made.ink.fill();
    made.ink.resetTransform();
    made.ink.globalCompositeOperation = 'source-over';
  }
  return made;
}

function eraseChosen(ink, { part, points }) {
  if (!points) return ink.clearRect(...part);
  ink.save();
  ink.globalCompositeOperation = 'destination-out';
  outline(ink, points);
  ink.fill();
  ink.restore();
}

const showFloat = () => {
  const { chosen } = desk;
  view.live = {
    layer: chosen.layer,
    paint(ink) {
      ink.save();
      ink.imageSmoothingEnabled = true;
      ink.imageSmoothingQuality = 'high';
      ink.drawImage(chosen.float.canvas, ...chosen.part);
      ink.restore();
    },
  };
};

/** Takes what is chosen out of the layer, so it can be moved. */
function lift() {
  const { chosen } = desk;
  const { picture } = view;
  if (chosen.float) return;
  chosen.float = copyOf(chosen);
  chosen.layer = picture.active;
  chosen.step = picture.begin();
  picture.touch(chosen.step, chosen.part);
  eraseChosen(picture.layer.ink, chosen);
  chosen.points = null;
  showFloat();
}

/** Leaves what was moved where it is now. */
export function settleChosen() {
  const { chosen } = desk;
  desk.chosen = null;
  if (!chosen) return;
  if (chosen.float) {
    const { picture, live } = view;
    const layer = picture.layers.find(({ id }) => id === chosen.layer);
    picture.touch(chosen.step, chosen.part);
    live.paint(layer.ink);
    settleInk(layer.ink);
    picture.finish(chosen.step);
    view.live = null;
    tell.changed();
  }
  refresh();
  tell.draw();
}

/** Puts it back where it was. True when there was something to put back. */
export function dropChosen() {
  const { chosen } = desk;
  if (!chosen) return false;
  desk.chosen = null;
  if (chosen.float) {
    view.live = null;
    view.picture.takeBack(chosen.step);
  }
  refresh();
  tell.draw();
  return Boolean(chosen.float);
}

/** Deletes what is chosen. */
export function eraseWhatIsChosen() {
  const { chosen } = desk;
  if (!chosen) return;
  const { picture } = view;
  desk.chosen = null;
  if (chosen.float) {
    view.live = null;
    picture.finish(chosen.step);
  } else picture.edit([chosen.part], (ink) => eraseChosen(ink, chosen));
  refresh();
  tell.changed();
  tell.draw();
}

export function chooseAll() {
  finishAll();
  desk.tool = 'select';
  desk.chosen = { part: [0, 0, view.picture.width, view.picture.height], points: null };
  refresh();
  tell.draw();
}

/** What Copy takes: what is chosen, or the whole picture as it is seen. */
export function whatToCopy() {
  const { chosen } = desk;
  if (!chosen) return view.picture.flat();
  if (!chosen.float) return copyOf(chosen);
  const [, , wide, high] = chosen.part;
  const made = makeSheet(wide, high);
  made.ink.imageSmoothingQuality = 'high';
  made.ink.drawImage(chosen.float.canvas, 0, 0, wide, high);
  return made;
}

/** A picture that comes in, in the middle of what can be seen. */
export function putIn(float) {
  finishAll();
  const { picture } = view;
  const { width, height } = float.canvas;
  const room = theRoom();
  const box = room.getBoundingClientRect();
  const middle = placeAt({
    clientX: box.left + room.clientWidth / 2,
    clientY: box.top + room.clientHeight / 2,
  });
  const at = (side, own, all) =>
    Math.round(Math.max(0, Math.min(Math.max(0, all - own), middle[side] - own / 2)));
  desk.tool = 'select';
  desk.chosen = {
    part: [at(0, width, picture.width), at(1, height, picture.height), width, height],
    points: null,
    float,
    layer: picture.active,
    step: picture.begin(),
  };
  showFloat();
  refresh();
  tell.draw();
}

/** Turns what is chosen. False when nothing is, so the picture has to turn. */
export function turnChosen(how) {
  const { chosen } = desk;
  if (!chosen) return false;
  lift();
  turnSheet(chosen.float.canvas, chosen.float.ink, how);
  const [x, y, wide, high] = chosen.part;
  if (how === 'left' || how === 'right')
    chosen.part = [
      Math.round(x + (wide - high) / 2),
      Math.round(y + (high - wide) / 2),
      high,
      wide,
    ];
  refresh();
  return true;
}

export function nudge(x, y) {
  if (!desk.chosen) return false;
  lift();
  const { part } = desk.chosen;
  desk.chosen.part = [part[0] + x, part[1] + y, part[2], part[3]];
  refresh();
  return true;
}

function startChoosing(tool, place, event) {
  const handle = handleAt(event);
  if (handle) {
    const from = desk.chosen.part;
    return {
      move(one) {
        const now = placeAt(one);
        const way = [now[0] - place[0], now[1] - place[1]];
        if (!desk.chosen.float && Math.hypot(...way) * view.zoom < 3) return;
        lift();
        desk.chosen.part =
          handle === 'move'
            ? [Math.round(from[0] + way[0]), Math.round(from[1] + way[1]), from[2], from[3]]
            : // At a corner a picture keeps its shape, unless ⇧ is held.
              dragPart(from, handle, way, !one.shiftKey);
        refresh();
      },
      end: () => tell.draw(),
      cancel: () => {},
    };
  }
  settleChosen();
  const { picture } = view;
  const kept = ([x, y]) => [
    Math.max(0, Math.min(picture.width, x)),
    Math.max(0, Math.min(picture.height, y)),
  ];
  const points = [kept(place)];
  const isFree = tool === 'lasso';
  return {
    move(one) {
      const at = kept(one.shiftKey && !isFree ? even(points[0], placeAt(one)) : placeAt(one));
      if (isFree) points.push(at);
      else points[1] = at;
      const part = inside(around(points), picture.width, picture.height);
      desk.chosen = part && { part, points: isFree ? points : null };
      refresh();
    },
    end() {
      const { chosen } = desk;
      if (chosen && Math.max(chosen.part[2], chosen.part[3]) * view.zoom < 4) desk.chosen = null;
      refresh();
      tell.draw();
    },
    cancel() {
      desk.chosen = null;
      refresh();
    },
  };
}

/* ---------- The ruler ---------- */

/** Points of the page: how wide it is, and how near a line has to begin to follow it. */
const RULER = { wide: 46, near: 14, turner: 150 };

export function toggleRuler() {
  const { picture } = view;
  desk.ruler = desk.ruler ? null : { x: picture.width / 2, y: picture.height / 2, angle: 0 };
  refresh();
}

/** Beside the upper edge and not on the ruler itself. */
function isAtRuler(place) {
  const away = onRuler(desk.ruler, place).away * view.zoom;
  return away <= 0 && away > -RULER.near;
}

/** "move", "turn", or '' beside it. */
export function rulerPart(place) {
  if (!desk.ruler) return '';
  const { away, along } = onRuler(desk.ruler, place);
  const [down, right] = [away * view.zoom, along * view.zoom];
  if (Math.hypot(right - RULER.turner, down - RULER.wide / 2) < 15) return 'turn';
  return down > 0 && down < RULER.wide ? 'move' : '';
}

function startRuler(part, place) {
  const from = { ...desk.ruler };
  const angleOf = ([x, y]) => Math.atan2(y - from.y, x - from.x);
  return {
    move(one) {
      const now = placeAt(one);
      desk.ruler =
        part === 'move'
          ? { ...from, x: from.x + now[0] - place[0], y: from.y + now[1] - place[1] }
          : { ...from, angle: steadyAngle(from.angle + angleOf(now) - angleOf(place)) };
      refresh();
    },
    end() {},
    cancel() {},
  };
}

function paintRuler(ink, [x, y], density) {
  const { angle } = desk.ruler;
  const far = 4000 * density;
  const wide = RULER.wide * density;
  ink.save();
  ink.translate(x, y);
  ink.rotate(angle);
  ink.fillStyle = '#f7f1dfd9';
  ink.fillRect(-far, 0, 2 * far, wide);
  ink.strokeStyle = '#6b5a2e';
  ink.lineWidth = density;
  ink.beginPath();
  ink.moveTo(-far, 0);
  ink.lineTo(far, 0);
  const gap = 10 * density;
  for (let at = -200; at <= 200; at++) {
    ink.moveTo(at * gap, 0);
    ink.lineTo(at * gap, (at % 5 ? 5 : 10) * density);
  }
  ink.stroke();
  ink.beginPath();
  ink.arc(RULER.turner * density, wide / 2, 12 * density, 0, 2 * Math.PI);
  ink.fillStyle = '#6b5a2e';
  ink.fill();
  ink.fillStyle = '#ffffff';
  ink.font = `600 ${15 * density}px sans-serif`;
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';
  ink.fillText('↻', RULER.turner * density, wide / 2);
  ink.fillStyle = '#4a3d1c';
  ink.font = `600 ${13 * density}px sans-serif`;
  const degrees = ((Math.round((-angle * 180) / Math.PI) % 180) + 180) % 180;
  ink.fillText(`${degrees}°`, 0, wide / 2 + 3 * density);
  ink.restore();
}

/* ---------- Above the picture ---------- */

/** `at` turns a place of the picture into one of the canvas. */
export function paintAbove(ink, at, density) {
  if (desk.ruler) paintRuler(ink, at([desk.ruler.x, desk.ruler.y]), density);
  const { chosen } = desk;
  if (shape?.tool === 'polygon' && shape.points.length) {
    const [x, y] = at(shape.points[0]);
    ink.beginPath();
    ink.arc(x, y, 4 * density, 0, 2 * Math.PI);
    ink.fillStyle = '#ffffff';
    ink.strokeStyle = '#0a7aff';
    ink.lineWidth = 1.5 * density;
    ink.fill();
    ink.stroke();
  }
  if (!chosen) return;
  const [x, y, wide, high] = chosen.part;
  const corners = chosen.points ?? [
    [x, y],
    [x + wide, y],
    [x + wide, y + high],
    [x, y + high],
  ];
  outline(ink, corners.map(at));
  ink.lineWidth = density;
  // White and black after each other can be seen on every color.
  ink.setLineDash([]);
  ink.strokeStyle = '#ffffff';
  ink.stroke();
  ink.setLineDash([4 * density, 4 * density]);
  ink.strokeStyle = '#000000';
  ink.stroke();
  ink.setLineDash([]);
  if (!isChooser(desk.tool)) return;
  const half = 3.5 * density;
  for (const id of Object.keys(HANDLES)) {
    const [left, top] = at(handlePlace(chosen.part, id));
    ink.fillStyle = '#ffffff';
    ink.strokeStyle = '#0a7aff';
    ink.fillRect(left - half, top - half, 2 * half, 2 * half);
    ink.strokeRect(left - half, top - half, 2 * half, 2 * half);
  }
}

/* ---------- Text ---------- */

const theField = () => $('.draw-field');
const fontOf = (size) => {
  const { family } = desk.font;
  const name = getComputedStyle(document.body);
  const list = fonts[family][1].replace(/var\((--[a-z]+)\)/, (_, one) =>
    name.getPropertyValue(one),
  );
  return inkFont(textLook(), size, list.trim());
};
/** The letters in the words of data/font-look.js. */
export function textLook() {
  const { own, weight, bold, italic, spacing } = desk.font;
  return { family: own, weight: weight || (bold ? 700 : 400), italic, spacing };
}
export function setTextLook({ family = '', weight = 400, italic = false, spacing = 0 }) {
  Object.assign(desk.font, { own: family, weight, bold: weight >= 600, italic, spacing });
}
const LINE = 1.25;

/** The field looks like the text will. */
export function dressField() {
  const field = theField();
  if (!field) return;
  const size = desk.size.text * view.zoom;
  field.style.font = fontOf(size);
  field.style.lineHeight = LINE;
  field.style.letterSpacing = spaceOf(textLook(), size);
  field.style.color = desk.colors[0];
  field.style.height = '0';
  field.style.height = `${field.scrollHeight}px`;
}

/** Text is written in a real field, so every keyboard and language works. */
function startText(place) {
  const field = Object.assign(document.createElement('textarea'), {
    ...{ className: 'draw-field', rows: 1, dir: 'auto', spellcheck: false },
  });
  field.dataset.extra = 'text';
  field.setAttribute('aria-label', 'Text on the picture');
  field.place = [place[0], place[1] - (desk.size.text * LINE) / 2];
  const [left, top] = pointOf(field.place);
  Object.assign(field.style, { left: `${left}px`, top: `${top}px` });
  field.addEventListener('input', dressField);
  field.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      field.value = '';
      finishText();
    }
  });
  theRoom().parentElement.append(field);
  dressField();
  setTimeout(() => field.focus());
}

/** Puts the text of the field onto the picture. True when there was a field. */
export function finishText() {
  const field = theField();
  if (!field) return false;
  const text = field.value.trimEnd();
  const wide = field.getBoundingClientRect().width / view.zoom;
  const [x, y] = field.place;
  field.remove();
  if (!text.trim() || !mayDraw()) return true;
  const { ink } = sheetFor(view.picture);
  const size = desk.size.text;
  const isTurned = isRightToLeft(text);
  ink.save();
  ink.font = fontOf(size);
  ink.letterSpacing = spaceOf(textLook(), size);
  ink.fillStyle = desk.colors[0];
  ink.textBaseline = 'middle';
  ink.direction = isTurned ? 'rtl' : 'ltr';
  ink.textAlign = isTurned ? 'right' : 'left';
  const lines = text.split('\n');
  const longest = Math.max(...lines.map((line) => ink.measureText(line).width));
  const from = isTurned ? x + wide : x;
  lines.forEach((line, at) => ink.fillText(line, from, y + (at + 0.5) * size * LINE));
  ink.restore();
  view.live = liveOf('text', 100);
  // Some letters reach out of their line.
  const part = [isTurned ? from - longest : from, y, longest, lines.length * size * LINE];
  settle(around([part, [part[0] + part[2], part[1] + part[3]]], size));
  return true;
}

/** Whatever is open becomes a part of the picture: text, a shape, or what was moved. */
export function finishAll() {
  finishText();
  finishShape();
  settleChosen();
}

export function dropAll() {
  theField()?.remove();
  const had = Boolean(shape);
  if (shape) dropShape();
  return dropChosen() || had;
}

/* ---------- The pointer ---------- */

let before = 'brush';
export function chooseTool(tool) {
  if (tool === desk.tool) return;
  if (tool === 'pick') before = desk.tool;
  // Whoever changes between the two ways to choose keeps what is chosen.
  if (isChooser(tool) && desk.chosen) finishShape();
  else finishAll();
  desk.tool = tool;
  tell.say('');
  refresh();
  tell.draw();
}

/** Starts what the tool does. Returns { move, end, cancel }, or nothing when it is done already. */
export function begin(event) {
  const place = placeAt(event);
  const onIt = rulerPart(place);
  if (onIt) return startRuler(onIt, place);
  if (finishText() && desk.tool === 'text') return;
  // The other end of some pens is an eraser.
  const tool = event.button === 5 ? 'eraser' : desk.tool;
  const which = event.button === 2 ? 1 : 0;
  const color = desk.colors[which];
  if (isChooser(tool)) return which ? undefined : startChoosing(tool, place, event);
  if (tool === 'pick') {
    pickAt(place, which);
    return {
      move: (one) => pickAt(placeAt(one), which),
      end: () => chooseTool(before),
      cancel() {},
    };
  }
  if (!mayDraw()) return;
  if (tool === 'text') return void startText(place);
  if (tool === 'fill') return void fillAt(place, color);
  if (isShape(tool))
    return startShape(tool, which ? desk.colors.toReversed() : [...desk.colors], place);
  return startStroke(tool, color, place, event);
}

/** While no button is held: the next side of a polygon follows the pointer. */
export function hover(event) {
  if (shape?.tool === 'polygon') {
    const at = placeAt(event);
    showShape([...shape.points, event.shiftKey ? straight(shape.points.at(-1), at) : at]);
  }
}
