/**
 * Liquid glass bends what is behind its rim, like a thick lens. An SVG filter moves the
 * pixels: a map says how far, with red for sideways and green for up and down.
 * Browsers that cannot filter a backdrop this way keep the plain blur.
 */
const supported =
  CSS.supports('backdrop-filter', 'url(#a)') && /Chrome\//.test(navigator.userAgent);
const NS = 'http://www.w3.org/2000/svg';
let defs;
let nextId = 1;

/** Draws the map for a rounded rectangle. The middle stays flat. */
function drawMap(width, height, radius, depth) {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d');
  const image = context.createImageData(width, height);
  const r = Math.min(radius, width / 2, height / 2);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const px = x + 0.5 - width / 2;
      const py = y + 0.5 - height / 2;
      const qx = Math.abs(px) - width / 2 + r;
      const qy = Math.abs(py) - height / 2 + r;
      const corner = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
      const inside = r - corner - Math.min(Math.max(qx, qy), 0);
      const nx = qx > 0 && qy > 0 ? qx / (corner || 1) : qx > qy ? 1 : 0;
      const ny = qx > 0 && qy > 0 ? qy / (corner || 1) : qx > qy ? 0 : 1;
      const t = Math.min(1, Math.max(0, inside / depth));
      const bend = (1 - Math.sqrt(1 - (1 - t) ** 2)) * 127;
      const at = (y * width + x) * 4;
      image.data[at] = 128 - Math.sign(px) * nx * bend;
      image.data[at + 1] = 128 - Math.sign(py) * ny * bend;
      image.data[at + 2] = 128;
      image.data[at + 3] = 255;
    }
  }
  context.putImageData(image, 0, 0);
  return canvas.toDataURL();
}

const make = (name, attributes, parent) => {
  const node = document.createElementNS(NS, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  parent.append(node);
  return node;
};

const lenses = new Map();
const blurs = new WeakMap();
const DEPTH = 14;

function createLens(element, blur) {
  if (!defs) {
    defs = document.createElementNS(NS, 'svg');
    defs.setAttribute('style', 'position:absolute;width:0;height:0');
    defs.setAttribute('aria-hidden', 'true');
    document.body.append(defs);
  }
  const id = `lens-${nextId++}`;
  const filter = make(
    'filter',
    { id, x: 0, y: 0, width: '100%', height: '100%', 'color-interpolation-filters': 'sRGB' },
    defs,
  );
  make('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: blur, result: 'soft' }, filter);
  const map = make('feImage', { x: 0, y: 0, preserveAspectRatio: 'none', result: 'map' }, filter);
  make(
    'feDisplacementMap',
    { in: 'soft', in2: 'map', scale: DEPTH * 2.4, xChannelSelector: 'R', yChannelSelector: 'G' },
    filter,
  );
  element.style.setProperty('--lens', `url(#${id})`);
  return { filter, map, timer: 0 };
}

function redraw(element, lens, width, height) {
  const radius = parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0;
  lens.map.setAttribute('href', drawMap(width, height, radius, DEPTH));
  element.classList.add('lens');
}

const observer = new ResizeObserver((entries) => {
  for (const { target } of entries) {
    const width = Math.round(target.offsetWidth);
    const height = Math.round(target.offsetHeight);
    if (!width || !height) continue;
    const isNew = !lenses.has(target);
    if (isNew) lenses.set(target, createLens(target, blurs.get(target)));
    const lens = lenses.get(target);
    lens.map.setAttribute('width', width);
    lens.map.setAttribute('height', height);
    // While the dock grows, its map only stretches. It is drawn again once the size rests.
    clearTimeout(lens.timer);
    if (isNew) redraw(target, lens, width, height);
    else lens.timer = setTimeout(redraw, 140, target, lens, width, height);
  }
});

/** Gives an element a lens that follows its size. `blur` softens what is behind it. */
export function addLens(element, blur = 3) {
  if (!supported) return;
  blurs.set(element, blur);
  for (const [old, lens] of lenses) {
    if (old.isConnected) continue;
    observer.unobserve(old);
    lens.filter.remove();
    lenses.delete(old);
  }
  observer.observe(element);
}
