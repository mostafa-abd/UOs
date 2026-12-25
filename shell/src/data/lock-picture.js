/** The form in which the locked screen gets its picture, see look.rs of universal-os-lock. */

/** So many points at most: sharp enough for a large screen, and 4 MB in memory. */
export const MOST_POINTS = 1_000_000;

/** The size of the picture, in the shape of the screen and never larger than it. */
export function sizeOnLock(width, height, density = 1) {
  const scale = Math.min(density, Math.sqrt(MOST_POINTS / (width * height)));
  return [width, height].map((side) => Math.max(16, Math.floor(side * scale)));
}

/**
 * The width and the height in 16 bits each, then red, green and blue of every point, as base64.
 * `data` has four bytes for each point, as a canvas gives them.
 */
export function packPicture(width, height, data) {
  const bytes = new Uint8Array(4 + width * height * 3);
  bytes.set([width & 255, width >> 8, height & 255, height >> 8]);
  for (let from = 0, to = 4; from < data.length; from += 4, to += 3) {
    bytes[to] = data[from];
    bytes[to + 1] = data[from + 1];
    bytes[to + 2] = data[from + 2];
  }
  // A function takes only so many values at once.
  const letters = [];
  for (let at = 0; at < bytes.length; at += 32768)
    letters.push(String.fromCharCode(...bytes.subarray(at, at + 32768)));
  return btoa(letters.join(''));
}
