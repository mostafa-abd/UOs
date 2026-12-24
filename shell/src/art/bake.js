/**
 * Turns the drawings of icons into plain points, once each. A drawing has shadows and many shapes,
 * and every part of the screen that changes would draw it again. Points cost almost nothing.
 *
 * Until an icon is ready its drawing is shown, so nothing ever waits for this.
 */

/** Larger than any icon on the screen, and a size that halves well for the small ones. */
const SIZE = 128;

const ready = new Map();
const waiting = new Set();
let isWorking = false;

const idle = () =>
  new Promise((done) =>
    globalThis.requestIdleCallback
      ? requestIdleCallback(done, { timeout: 1500 })
      : setTimeout(done, 30),
  );

async function load(address) {
  const image = new Image();
  image.src = address;
  await image.decode();
  return image;
}

let canvas;
async function bake(address) {
  const image = await load(address);
  canvas ??= document.createElement('canvas');
  // Setting the size also wipes what was there.
  canvas.width = canvas.height = SIZE * Math.min(2, Math.ceil(devicePixelRatio));
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
  const points = canvas.toDataURL();
  // Known to the browser before it is used, so that no icon is empty for a moment.
  await load(points);
  return points;
}

async function work() {
  if (isWorking) return;
  isWorking = true;
  for (const address of waiting) {
    await idle();
    try {
      const points = await bake(address);
      ready.set(address, points);
      for (const shown of document.querySelectorAll('img.icon'))
        if (shown.getAttribute('src') === address) shown.src = points;
    } catch {
      // The drawing stays, which looks the same.
    }
    waiting.delete(address);
  }
  isWorking = false;
}

/** The points of a drawing, or the drawing itself until they are there. */
export function baked(address) {
  const points = ready.get(address);
  if (points || !globalThis.document?.createElement) return points ?? address;
  if (!waiting.has(address)) {
    waiting.add(address);
    work();
  }
  return address;
}
