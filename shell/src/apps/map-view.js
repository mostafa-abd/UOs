/** The map itself: pictures from OpenStreetMap that can be dragged and zoomed, with pins on top. */
import { esc } from '../core/dom.js';
import { isDark, reducedMotion } from '../core/prefs.js';
import { call } from '../core/system.js';
import {
  distance,
  moved,
  scaleFor,
  tilesFor,
  toPixels,
  viewOf,
  zoomed,
  ZOOMS,
} from '../data/map-math.js';

const AT_ONCE = 12;
/** So many pictures stay in the memory while the window is open. */
const KEPT = 240;

/** One element for good, so that a redraw of the window never touches the pictures. */
export const map = document.createElement('div');
map.className = 'map-view';
map.dataset.extra = 'map';
map.tabIndex = 0;
map.setAttribute('role', 'application');
map.setAttribute('aria-label', 'Map');
map.innerHTML =
  '<div class="map-tiles"></div><svg class="map-way" aria-hidden="true"><path/><path/></svg><div class="map-pins"></div><div class="map-scale"><i></i><span></span></div>';
const [layer, way, pinBox, scale] = map.children;

let view = { lat: 27, lon: 30, zoom: 5 };
let pins = [];
let line = [];
let onMoved = () => {};
let onPin = () => {};
let onProblem = () => {};
let flight = null;

/** Pictures by [zoom, column, row]: an address, or null while they are on their way. */
const pictures = new Map();
const elements = new Map();
let waiting = [];
let isAsking = false;

export const viewNow = () => view;
const size = () => [map.clientWidth || 800, map.clientHeight || 600];

/* ---------- Pictures ---------- */

async function askForTiles() {
  if (isAsking || !waiting.length) return;
  isAsking = true;
  const some = waiting.splice(0, AT_ONCE);
  let failed = true;
  try {
    const answers = await call(
      'maps.tiles',
      some.map((key) => key.split('/').map(Number)),
    );
    answers.forEach((data, i) => {
      if (data) pictures.set(some[i], `data:image/png;base64,${data}`);
      else pictures.delete(some[i]);
    });
    failed = answers.every((data) => !data);
  } catch {
    some.forEach((key) => pictures.delete(key));
  }
  isAsking = false;
  onProblem(failed ? 'The map could not be loaded. Is there an internet connection?' : '');
  if (failed) waiting = [];
  else draw();
}

function drawTiles(width, height) {
  const wanted = tilesFor(view, width, height);
  const shown = new Set(wanted.map(({ key }) => key));
  waiting = waiting.filter((key) => pictures.has(key));
  let complete = true;
  for (const { key, tile, x, y, size: side } of wanted) {
    const name = tile.join('/');
    if (!pictures.has(name)) {
      pictures.set(name, null);
      waiting.push(name);
    }
    const address = pictures.get(name);
    complete &&= Boolean(address);
    let element = elements.get(key);
    if (!element && address) {
      element = Object.assign(new Image(), { src: address, alt: '', draggable: false });
      elements.set(key, element);
      layer.append(element);
    }
    // One pixel more hides the line between two pictures.
    if (element)
      element.style.cssText = `width:${side + 1}px;transform:translate(${x}px,${y}px);z-index:1`;
  }
  for (const [key, element] of elements) {
    if (shown.has(key)) continue;
    // The pictures of the last zoom step stay below until all new ones are there.
    const [zoom, column, row] = key.split('/').map(Number);
    const side = 256 * 2 ** (view.zoom - zoom);
    const [cx, cy] = toPixels(view, view.zoom);
    const [x, y] = [column * side - cx + width / 2, row * side - cy + height / 2];
    const isOut = x > width || y > height || x + side < 0 || y + side < 0;
    if (complete || isOut) {
      element.remove();
      elements.delete(key);
    } else
      element.style.cssText = `width:${side + 1}px;transform:translate(${x}px,${y}px);z-index:0`;
  }
  if (pictures.size > KEPT)
    for (const [name, address] of pictures) {
      if (pictures.size <= KEPT) break;
      if (address && !wanted.some(({ tile }) => tile.join('/') === name)) pictures.delete(name);
    }
  askForTiles();
}

/* ---------- What lies on it ---------- */

/** Where a place is in the window. */
export function pointOf(place) {
  const [width, height] = size();
  const [cx, cy] = toPixels(view, view.zoom);
  const [x, y] = toPixels(place, view.zoom);
  return [x - cx + width / 2, y - cy + height / 2];
}

export function draw() {
  if (!map.isConnected) return;
  map.classList.toggle('dark', isDark());
  const [width, height] = size();
  drawTiles(width, height);
  for (const [i, pin] of pins.entries()) {
    const [x, y] = pointOf(pin);
    pinBox.children[i].style.transform = `translate(${x}px,${y}px)`;
  }
  const path = line
    .map(([lon, lat], i) => {
      const [x, y] = pointOf({ lat, lon });
      return `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`;
    })
    .join('');
  for (const part of way.children) part.setAttribute('d', path);
  const { meters, width: long } = scaleFor(view);
  scale.children[0].style.width = `${long}px`;
  scale.children[1].textContent = distance(meters);
}

export function setPins(list) {
  pins = list;
  pinBox.innerHTML = pins
    .map(
      ({ kind = '', name }, i) =>
        `<button class="map-pin ${kind}" data-pin="${i}" aria-label="${esc(name)}" title="${esc(name)}"><i></i></button>`,
    )
    .join('');
  draw();
}

export function setLine(points) {
  // A long way has thousands of points, and half a pixel cannot be seen.
  const step = Math.ceil(points.length / 3000);
  line = points.filter((_, i) => i % step === 0 || i === points.length - 1);
  draw();
}

/* ---------- Moving ---------- */

function look(next) {
  view = next;
  draw();
  onMoved(view);
}

/** Goes to a view. A short way is shown as a move, a long one is a jump. */
export function goTo(next) {
  cancelAnimationFrame(flight);
  const from = view;
  const [x, y] = pointOf(next);
  const [width, height] = size();
  const isFar = Math.abs(x - width / 2) > width * 2 || Math.abs(y - height / 2) > height * 2;
  if (isFar || reducedMotion() || !map.isConnected) return look(next);
  const start = performance.now();
  const step = (now) => {
    const part = Math.min(1, (now - start) / 350);
    const ease = 1 - (1 - part) ** 3;
    const between = (key) => from[key] + (next[key] - from[key]) * ease;
    look({ lat: between('lat'), lon: between('lon'), zoom: between('zoom') });
    if (part < 1) flight = requestAnimationFrame(step);
  };
  flight = requestAnimationFrame(step);
}

export function goToAll(places, most) {
  const [width, height] = size();
  goTo(viewOf(places, Math.max(120, width - 120), Math.max(120, height - 140), most));
}

export const zoomBy = (steps) => goTo(zoomed(view, Math.round(view.zoom + steps)));

const fromMiddle = ({ clientX, clientY }) => {
  const box = map.getBoundingClientRect();
  return [clientX - box.left - box.width / 2, clientY - box.top - box.height / 2];
};
export const placeUnder = (event) => {
  const { lat, lon } = moved(view, ...fromMiddle(event));
  return { lat, lon };
};

const KEYS = { ArrowLeft: [-80, 0], ArrowRight: [80, 0], ArrowUp: [0, -80], ArrowDown: [0, 80] };

/** `events` are { moved, pin, problem }. */
export function startMap(events) {
  ({ moved: onMoved, pin: onPin, problem: onProblem } = events);
  map.addEventListener('pointerdown', (event) => {
    if (event.button !== 0 || event.target.closest('button')) return;
    event.preventDefault();
    map.focus({ preventScroll: true });
    cancelAnimationFrame(flight);
    let [x, y] = [event.clientX, event.clientY];
    map.setPointerCapture(event.pointerId);
    map.classList.add('dragged');
    const move = ({ clientX, clientY }) => {
      look(moved(view, x - clientX, y - clientY));
      [x, y] = [clientX, clientY];
    };
    const end = () => {
      map.classList.remove('dragged');
      map.removeEventListener('pointermove', move);
      map.removeEventListener('pointerup', end);
      map.removeEventListener('pointercancel', end);
    };
    map.addEventListener('pointermove', move);
    map.addEventListener('pointerup', end);
    map.addEventListener('pointercancel', end);
  });
  map.addEventListener(
    'wheel',
    (event) => {
      event.preventDefault();
      cancelAnimationFrame(flight);
      const steps = event.deltaMode ? event.deltaY / 3 : event.deltaY / 120;
      const zoom = view.zoom - Math.max(-1, Math.min(1, steps)) * 0.5;
      look(zoomed(view, zoom, fromMiddle(event)));
    },
    { passive: false },
  );
  map.addEventListener('dblclick', (event) => {
    if (event.target.closest('button')) return;
    goTo(zoomed(view, Math.min(ZOOMS[1], Math.floor(view.zoom) + 1), fromMiddle(event)));
  });
  map.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const { key } = event;
    if (KEYS[key]) look(moved(view, ...KEYS[key]));
    else if (key === '+' || key === '=') zoomBy(1);
    else if (key === '-') zoomBy(-1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  map.addEventListener('click', ({ target }) => {
    const pin = target.closest('[data-pin]');
    if (pin) onPin(Number(pin.dataset.pin));
  });
  new ResizeObserver(draw).observe(map);
}

/** The pictures take some memory, so they go with the window. */
export function forgetPictures() {
  pictures.clear();
  elements.forEach((element) => element.remove());
  elements.clear();
  waiting = [];
}

export function setView(next) {
  view = next;
}
