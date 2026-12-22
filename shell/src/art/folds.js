/**
 * "Dunes": a field of satin folds, computed instead of stored as an image.
 * Each fold is a smooth curve x = f(y). A pixel between two curves is shaded from
 * the shadow of the fold on its left up to the lit rim of the fold on its right.
 */

/** Curve positions at y = 0, 1/4, 1/2, 3/4 and 1, in fractions of the width. */
const FOLDS = [
  [0.17, 0.3, 0.2, 0.05, -0.04],
  [0.44, 0.5, 0.33, 0.14, 0.03],
  [0.8, 0.73, 0.5, 0.26, 0.15],
  [1.03, 0.9, 0.7, 0.51, 0.43],
  [1.18, 1.03, 0.87, 0.73, 0.68],
  [1.4, 1.2, 1.05, 0.93, 0.88],
];

/** Shadow, body and lit color of the area to the left of each fold. */
const LIGHT = [
  [
    [126, 86, 44],
    [196, 152, 92],
    [240, 222, 192],
  ],
  [
    [74, 50, 34],
    [150, 112, 80],
    [236, 220, 204],
  ],
  [
    [78, 57, 45],
    [152, 126, 108],
    [230, 216, 206],
  ],
  [
    [82, 64, 58],
    [160, 140, 134],
    [219, 206, 203],
  ],
  [
    [33, 28, 54],
    [70, 66, 98],
    [140, 136, 162],
  ],
  [
    [36, 48, 64],
    [104, 124, 146],
    [186, 198, 210],
  ],
  [
    [122, 126, 136],
    [206, 208, 214],
    [250, 249, 247],
  ],
];

const mix = (a, b, t) => a + (b - a) * t;
const smooth = (t) => t * t * (3 - 2 * t);

/** Catmull-Rom interpolation through evenly spaced points. */
export function curveAt(points, t) {
  const scaled = Math.min(0.99999, Math.max(0, t)) * (points.length - 1);
  const i = Math.floor(scaled);
  const u = scaled - i;
  const p1 = points[i];
  const p2 = points[i + 1];
  const p0 = points[i - 1] ?? 2 * p1 - p2;
  const p3 = points[i + 2] ?? 2 * p2 - p1;
  return (
    0.5 *
    (2 * p1 +
      (p2 - p0) * u +
      (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u +
      (3 * p1 - p0 - 3 * p2 + p3) * u ** 3)
  );
}

export function drawFolds(canvas, width, height, dark) {
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d');
  const image = context.createImageData(width, height);
  const data = image.data;
  const rim = Math.max(1.2, width / 620);
  const dim = dark ? 0.42 : 1;

  for (let y = 0; y < height; y++) {
    const v = y / (height - 1);
    const edges = FOLDS.map((fold) => curveAt(fold, v) * width);
    const slant = FOLDS.map((fold, i) => {
      const slope = (curveAt(fold, v + 0.01) * width - edges[i]) / (0.01 * height);
      return 1 / Math.hypot(1, slope);
    });

    for (let x = 0; x < width; x++) {
      let band = 0;
      while (band < edges.length && x > edges[band]) band++;
      const left = band ? edges[band - 1] : edges[0] - width * 0.42;
      const right = band < edges.length ? edges[band] : Math.max(width * 1.15, left + width * 0.3);
      const t = (x - left) / Math.max(1, right - left);
      const [shadow, body, lit] = LIGHT[band];
      const split = 0.46 + 0.12 * Math.sin(v * 5 + band * 1.7);
      const inShadow = t < split;
      const amount = smooth(inShadow ? t / split : (t - split) / (1 - split));

      // The rim is a thin bright line that catches the light on each fold.
      const toRight = band < edges.length ? (right - x) * slant[band] : Infinity;
      const toLeft = band ? (x - left) * slant[band - 1] : Infinity;
      const glow = Math.max(0, 1 - Math.min(toRight / (rim * 2.2), toLeft / rim));
      const contact = band ? Math.exp(-toLeft / (width * 0.018)) * 0.22 : 0;

      const at = (y * width + x) * 4;
      for (let c = 0; c < 3; c++) {
        const base = inShadow ? mix(shadow[c], body[c], amount) : mix(body[c], lit[c], amount);
        const cooled = base * (1 - contact) * (dark ? dim * [0.92, 0.96, 1.12][c] : 1);
        data[at + c] = mix(cooled, dark ? 176 : 250 - c * 5, smooth(glow) * (dark ? 0.75 : 0.9));
      }
      data[at + 3] = 255;
    }
  }
  context.putImageData(image, 0, 0);
}
