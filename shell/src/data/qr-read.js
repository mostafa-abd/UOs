/**
 * Reads a QR code (ISO/IEC 18004) in a picture of the screen. Such a picture is sharp and flat, so
 * the three large squares in the corners are enough to know where every module is, also when the
 * code is turned. Damaged parts are repaired with the checking bytes, as in every reader.
 */

/** Per level L, M, Q, H and version: checking bytes in each block, and the number of blocks. */
const CHECK = [
  '7,10,15,20,26,18,20,24,30,18,20,24,26,30,22,24,28,30,28,28,28,28,30,30,26,28,30,30,30,30,30,30,30,30,30,30,30,30,30,30',
  '10,16,26,18,24,16,18,22,22,26,30,22,22,24,24,28,28,26,26,26,26,28,28,28,28,28,28,28,28,28,28,28,28,28,28,28,28,28,28,28',
  '13,22,18,26,18,24,18,22,20,24,28,26,24,20,30,24,28,28,26,30,28,30,30,30,30,28,30,30,30,30,30,30,30,30,30,30,30,30,30,30',
  '17,28,22,16,22,28,26,26,24,28,24,28,22,24,24,30,28,28,26,28,30,24,30,30,30,30,30,30,30,30,30,30,30,30,30,30,30,30,30,30',
].map((line) => line.split(',').map(Number));
const BLOCKS = [
  '1,1,1,1,1,2,2,2,2,4,4,4,4,4,6,6,6,6,7,8,8,9,9,10,12,12,12,13,14,15,16,17,18,19,19,20,21,22,24,25',
  '1,1,1,2,2,4,4,4,5,5,5,8,9,9,10,10,11,13,14,16,17,17,18,20,21,23,25,26,28,29,31,33,35,37,38,40,43,45,47,49',
  '1,1,2,2,4,4,6,6,8,8,8,10,12,16,12,17,16,18,21,20,23,23,25,27,29,34,34,35,38,40,43,45,48,51,53,56,59,62,65,68',
  '1,1,2,4,4,4,5,6,8,8,11,11,16,16,18,16,19,21,25,25,25,34,30,32,35,37,40,42,45,48,51,54,57,60,63,66,70,74,77,81',
].map((line) => line.split(',').map(Number));
/** The two bits of the level as they stand in the code. */
const LEVELS = [1, 0, 3, 2];
const MOST_SQUARES = 14;

/* ---------- From colors to dark and light ---------- */

/** The brightness that parts the picture best into two groups (Otsu). */
function limitOf(grays) {
  const count = new Array(256).fill(0);
  for (const gray of grays) count[gray]++;
  const sum = count.reduce((all, amount, gray) => all + amount * gray, 0);
  let [below, sumBelow, best, limit] = [0, 0, -1, 127];
  for (let gray = 0; gray < 256; gray++) {
    below += count[gray];
    sumBelow += count[gray] * gray;
    const above = grays.length - below;
    if (!below || !above) continue;
    const difference = sumBelow / below - (sum - sumBelow) / above;
    const between = below * above * difference * difference;
    if (between > best) [best, limit] = [between, gray];
  }
  return limit;
}

function darkOf({ data, width, height }) {
  const grays = new Uint8Array(width * height);
  for (let i = 0; i < grays.length; i++)
    grays[i] = (data[i * 4] * 77 + data[i * 4 + 1] * 151 + data[i * 4 + 2] * 28) >> 8;
  const limit = limitOf(grays);
  return grays.map((gray) => (gray <= limit ? 1 : 0));
}

/* ---------- The three squares ---------- */

/** Whether five runs are dark and light as 1:1:3:1:1. Answers with the size of a module or 0. */
function moduleOf(runs) {
  const size = runs.reduce((sum, run) => sum + run, 0) / 7;
  if (size < 1) return 0;
  const isNear = (run, parts) => Math.abs(run - size * parts) <= size * parts * 0.5 + 0.5;
  return runs.every((run, i) => isNear(run, i === 2 ? 3 : 1)) ? size : 0;
}

/** Follows a line through the middle of a square, both ways, and finds its middle again. */
function across(isDark, x, y, dx, dy) {
  const runs = [0, 0, 0, 0, 0];
  const walk = (sign, order) => {
    let [px, py] = sign > 0 ? [x + dx, y + dy] : [x, y];
    for (const part of order) {
      const wanted = part % 2 === 0;
      while (isDark(px, py) === wanted) {
        runs[part]++;
        px += dx * sign;
        py += dy * sign;
      }
    }
    return [px, py];
  };
  const [endX, endY] = walk(-1, [2, 1, 0]);
  walk(1, [2, 3, 4]);
  const size = moduleOf(runs);
  if (!size) return null;
  const start = dx ? endX : endY;
  return { size, middle: start + 1 + runs[0] + runs[1] + runs[2] / 2 };
}

function findSquares(dark, width, height) {
  const isDark = (x, y) =>
    x >= 0 && y >= 0 && x < width && y < height ? dark[y * width + x] === 1 : null;
  const found = [];
  for (let y = 0; y < height; y++) {
    const runs = [];
    let start = 0;
    for (let x = 1; x <= width; x++) {
      if (x < width && isDark(x, y) === isDark(start, y)) continue;
      runs.push(x - start);
      const last = runs.slice(-5);
      if (isDark(start, y) && last.length === 5 && moduleOf(last)) {
        const middle = Math.floor(x - last[4] - last[3] - last[2] / 2);
        const down = across(isDark, middle, y, 0, 1);
        const along = down && across(isDark, middle, Math.floor(down.middle), 1, 0);
        if (along && Math.max(along.size, down.size) < Math.min(along.size, down.size) * 1.5)
          note(found, { x: along.middle, y: down.middle, size: (along.size + down.size) / 2 });
      }
      start = x;
    }
  }
  return found.sort((a, b) => b.count - a.count).slice(0, MOST_SQUARES);
}

function note(found, square) {
  const same = found.find(
    ({ x, y, size }) =>
      Math.hypot(x - square.x, y - square.y) < size * 2 && size < square.size * 1.6,
  );
  if (!same) return found.push({ ...square, count: 1 });
  same.count++;
  for (const key of ['x', 'y', 'size']) same[key] += (square[key] - same[key]) / same.count;
}

/** Three squares that could belong together: the corner first, then right of it, then below. */
function* corners(squares) {
  for (const corner of squares)
    for (const right of squares)
      for (const below of squares) {
        if (corner === right || corner === below || right === below) continue;
        const [ax, ay] = [right.x - corner.x, right.y - corner.y];
        const [bx, by] = [below.x - corner.x, below.y - corner.y];
        const [a, b] = [Math.hypot(ax, ay), Math.hypot(bx, by)];
        const isSquare = Math.abs(a - b) < Math.max(a, b) * 0.12;
        const turn = (ax * by - ay * bx) / (a * b);
        const sizes = [corner.size, right.size, below.size];
        const isEven = Math.max(...sizes) < Math.min(...sizes) * 1.5;
        if (isSquare && isEven && turn > 0.95) yield { corner, a: [ax, ay], b: [bx, by], sizes };
      }
}

/* ---------- From modules to bytes ---------- */

const countOf = (value) => {
  let count = 0;
  for (let rest = value; rest; rest &= rest - 1) count++;
  return count;
};

function withCheck(value, bits, divisor) {
  let rest = value;
  for (let i = 0; i < bits; i++) rest = (rest << 1) ^ ((rest >> (bits - 1)) * divisor);
  return (value << bits) | rest;
}

/** The level and the mask, the nearest of all 32 that there are. */
function formatOf(at, size) {
  let [first, second] = [0, 0];
  for (let i = 0; i < 15; i++) {
    const near = i < 6 ? [8, i] : i < 8 ? [8, i + 1] : i === 8 ? [7, 8] : [14 - i, 8];
    const far = i < 8 ? [size - 1 - i, 8] : [8, size - 15 + i];
    first |= at(...near) << i;
    second |= at(...far) << i;
  }
  let best = { distance: 4 };
  for (let value = 0; value < 32; value++) {
    const code = withCheck(value, 10, 0x537) ^ 0x5412;
    const distance = Math.min(countOf(code ^ first), countOf(code ^ second));
    if (distance < best.distance)
      best = { distance, level: LEVELS.indexOf(value >> 3), mask: value & 7 };
  }
  return best.distance < 4 ? best : null;
}

const masks = [
  (x, y) => (x + y) % 2,
  (x, y) => y % 2,
  (x) => x % 3,
  (x, y) => (x + y) % 3,
  (x, y) => (Math.floor(x / 3) + Math.floor(y / 2)) % 2,
  (x, y) => ((x * y) % 2) + ((x * y) % 3),
  (x, y) => (((x * y) % 2) + ((x * y) % 3)) % 2,
  (x, y) => (((x + y) % 2) + ((x * y) % 3)) % 2,
];

function marksOf(version, size) {
  if (version === 1) return [];
  const count = Math.floor(version / 7) + 2;
  const step = version === 32 ? 26 : Math.ceil((version * 4 + 4) / (count * 2 - 2)) * 2;
  return [6, ...Array.from({ length: count - 1 }, (_, i) => size - 7 - (count - 2 - i) * step)];
}

/** Modules that hold no data: squares, lines, marks, the format and the version. */
function fixedOf(version, size) {
  const marks = marksOf(version, size);
  const last = marks.length - 1;
  const isMark = (x, y) =>
    marks.some((mx, i) =>
      marks.some((my, j) => {
        const isCorner = (i === 0 && j === 0) || (i === 0 && j === last) || (i === last && j === 0);
        return !isCorner && Math.abs(x - mx) < 3 && Math.abs(y - my) < 3;
      }),
    );
  return (x, y) =>
    x === 6 ||
    y === 6 ||
    (x < 9 && y < 9) ||
    (x < 9 && y > size - 9) ||
    (y < 9 && x > size - 9) ||
    (version > 6 && ((x < 6 && y > size - 12) || (y < 6 && x > size - 12))) ||
    isMark(x, y);
}

function bytesOf(at, version, size, mask) {
  const isFixed = fixedOf(version, size);
  const bytes = [];
  let [byte, count, up] = [0, 0, true];
  for (let right = size - 1; right > 0; right -= 2) {
    if (right === 6) right = 5;
    for (let i = 0; i < size; i++) {
      const y = up ? size - 1 - i : i;
      for (const x of [right, right - 1]) {
        if (isFixed(x, y)) continue;
        byte = (byte << 1) | (at(x, y) ^ (masks[mask](x, y) === 0 ? 1 : 0));
        if (++count % 8 === 0) {
          bytes.push(byte);
          byte = 0;
        }
      }
    }
    up = !up;
  }
  return bytes;
}

/* ---------- Repairing ---------- */

const EXP = [];
const LOG = [];
for (let i = 0, value = 1; i < 255; i++) {
  EXP[i] = value;
  LOG[value] = i;
  value = value < 128 ? value << 1 : (value << 1) ^ 0x11d;
}
const times = (a, b) => (a && b ? EXP[(LOG[a] + LOG[b]) % 255] : 0);
const over = (a, b) => (a ? EXP[(LOG[a] - LOG[b] + 255) % 255] : 0);
const powerOf = (value, count) => EXP[(LOG[value] * count) % 255];
/** The value of a polynomial, the smallest power first. */
const valueAt = (list, x) => list.reduceRight((sum, one) => times(sum, x) ^ one, 0);

/** Repairs a block in place. False when too much of it is wrong. */
export function repair(block, checks) {
  const reversed = () => [...block].reverse();
  const signs = Array.from({ length: checks }, (_, i) => valueAt(reversed(), EXP[i]));
  if (signs.every((sign) => sign === 0)) return true;
  // Berlekamp and Massey: the shortest rule that makes these signs knows the wrong places.
  let [rule, old] = [[1], [1]];
  let [length, shift, last] = [0, 1, 1];
  for (let n = 0; n < checks; n++) {
    let wrong = signs[n];
    for (let i = 1; i <= length; i++) wrong ^= times(rule[i] ?? 0, signs[n - i]);
    if (!wrong) {
      shift++;
      continue;
    }
    const before = [...rule];
    const factor = over(wrong, last);
    old.forEach((one, i) => (rule[i + shift] = (rule[i + shift] ?? 0) ^ times(factor, one)));
    for (let i = 0; i < rule.length; i++) rule[i] ??= 0;
    if (2 * length <= n) {
      [length, old, last, shift] = [n + 1 - length, before, wrong, 1];
    } else shift++;
  }
  const places = [];
  for (let i = 0; i < block.length; i++)
    if (valueAt(rule, EXP[(255 - i) % 255]) === 0) places.push(i);
  if (places.length !== length || length * 2 > checks) return false;
  // Forney: how wrong each of them is.
  const product = Array.from({ length: checks }, (_, i) =>
    signs.slice(0, i + 1).reduce((sum, sign, j) => sum ^ times(sign, rule[i - j] ?? 0), 0),
  );
  for (const place of places) {
    const x = EXP[(255 - place) % 255];
    const slope = rule.reduce(
      (sum, one, i) => (i % 2 ? sum ^ times(one, powerOf(x, i - 1)) : sum),
      0,
    );
    if (!slope) return false;
    block[block.length - 1 - place] ^= times(EXP[place], over(valueAt(product, x), slope));
  }
  return Array.from({ length: checks }, (_, i) => valueAt(reversed(), EXP[i])).every((one) => !one);
}

/** Takes the woven blocks apart, repairs them and joins what they hold. */
function dataOf(bytes, version, level) {
  const [checks, count] = [CHECK[level][version - 1], BLOCKS[level][version - 1]];
  const short = Math.floor(bytes.length / count);
  const firstLong = count - (bytes.length % count);
  const blocks = Array.from({ length: count }, () => []);
  let at = 0;
  for (let i = 0; i <= short - checks; i++)
    blocks.forEach((block, n) => (i < short - checks || n >= firstLong) && block.push(bytes[at++]));
  for (let i = 0; i < checks; i++) blocks.forEach((block) => block.push(bytes[at++]));
  const data = [];
  for (const block of blocks) {
    if (!repair(block, checks)) return null;
    data.push(...block.slice(0, -checks));
  }
  return data;
}

/* ---------- From bytes to text ---------- */

const LETTERS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:';

function textOf(data, version) {
  let at = 0;
  const left = () => data.length * 8 - at;
  const take = (count) => {
    let value = 0;
    for (let i = 0; i < count; i++, at++)
      value = (value << 1) | (((data[at >> 3] ?? 0) >> (7 - (at & 7))) & 1);
    return value;
  };
  const size = (small, middle, large) => (version < 10 ? small : version < 27 ? middle : large);
  const parts = [];
  const add = (text) => parts.push(...new TextEncoder().encode(text));
  while (left() >= 4) {
    const kind = take(4);
    if (kind === 0) break;
    if (kind === 7) {
      // Which letters follow. Nearly always UTF-8, and so it is read.
      const first = take(8);
      if (first >> 7) take(first >> 6 === 2 ? 8 : 16);
    } else if (kind === 1) {
      let count = take(size(10, 12, 14));
      for (; count >= 3; count -= 3) add(String(take(10)).padStart(3, '0'));
      if (count) add(String(take(count === 2 ? 7 : 4)).padStart(count, '0'));
    } else if (kind === 2) {
      let count = take(size(9, 11, 13));
      for (; count >= 2; count -= 2) {
        const pair = take(11);
        add((LETTERS[Math.floor(pair / 45)] ?? '') + LETTERS[pair % 45]);
      }
      if (count) add(LETTERS[take(6)] ?? '');
    } else if (kind === 4) {
      const count = take(size(8, 16, 16));
      if (count * 8 > left()) return null;
      for (let i = 0; i < count; i++) parts.push(take(8));
    } else return null;
  }
  const bytes = new Uint8Array(parts);
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes) || null;
  } catch {
    return new TextDecoder('latin1').decode(bytes);
  }
}

/* ---------- All of it ---------- */

function readAt(dark, width, height, { corner, a, b, sizes }) {
  const module = sizes.reduce((sum, size) => sum + size, 0) / 3;
  const guess = (Math.hypot(...a) + Math.hypot(...b)) / 2 / module + 7;
  const nearest = Math.round((guess - 17) / 4);
  for (const version of [nearest, nearest - 1, nearest + 1]) {
    if (version < 1 || version > 40) continue;
    const size = version * 4 + 17;
    const at = (i, j) => {
      const [u, v] = [(i - 3) / (size - 7), (j - 3) / (size - 7)];
      const x = Math.floor(corner.x + a[0] * u + b[0] * v);
      const y = Math.floor(corner.y + a[1] * u + b[1] * v);
      return x >= 0 && y >= 0 && x < width && y < height ? dark[y * width + x] : 0;
    };
    const format = formatOf(at, size);
    const data = format && dataOf(bytesOf(at, version, size, format.mask), version, format.level);
    const text = data && textOf(data, version);
    if (text) return text;
  }
  return null;
}

/** The text of the first code in a picture { data, width, height }, or null. */
export function readQr(picture) {
  const { width, height } = picture;
  const dark = darkOf(picture);
  // Light on dark, as in many apps at night, is tried as well.
  for (const view of [dark, dark.map((one) => 1 - one)])
    for (const corner of corners(findSquares(view, width, height))) {
      const text = readAt(view, width, height, corner);
      if (text) return text;
    }
  return null;
}
