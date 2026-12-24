/**
 * Draws a QR code (ISO/IEC 18004) for an address or for the password of a Wi-Fi. It holds up to
 * 213 bytes, and a camera still reads it when 15 percent of it cannot be seen.
 */

/** For each size, with level M: how many bytes check each block, and how many blocks there are. */
const CHECK = [10, 16, 26, 18, 24, 16, 18, 22, 22, 26];
const BLOCKS = [1, 1, 1, 2, 2, 4, 4, 4, 5, 5];

/* ---------- Bytes ---------- */

/** Bytes of a code with this version, before any are set aside for checking. */
function room(version) {
  let modules = (16 * version + 128) * version + 64;
  if (version > 1) {
    const marks = Math.floor(version / 7) + 2;
    modules -= (25 * marks - 10) * marks - 55;
    if (version > 6) modules -= 36;
  }
  return modules >> 3;
}

const space = (version) => room(version) - CHECK[version - 1] * BLOCKS[version - 1];
const countBits = (version) => (version < 10 ? 8 : 16);

/** Multiplies in the field with 256 numbers that the checking bytes are made in. */
function times(a, b) {
  let result = 0;
  for (let bit = 7; bit >= 0; bit--) {
    result = (result << 1) ^ ((result >> 7) * 0x11d);
    result ^= ((b >> bit) & 1) * a;
  }
  return result;
}

function checkBytes(data, count) {
  const divisor = Array(count - 1)
    .fill(0)
    .concat(1);
  let root = 1;
  for (let i = 0; i < count; i++) {
    for (let j = 0; j < count; j++) divisor[j] = times(divisor[j], root) ^ (divisor[j + 1] ?? 0);
    root = times(root, 2);
  }
  const rest = Array(count).fill(0);
  for (const byte of data) {
    const factor = byte ^ rest.shift();
    rest.push(0);
    divisor.forEach((one, i) => (rest[i] ^= times(one, factor)));
  }
  return rest;
}

/** The text with its length in front, filled up, cut into blocks and woven together. */
function bytesOf(text, version) {
  const bits = [];
  const add = (value, count) => {
    for (let bit = count - 1; bit >= 0; bit--) bits.push((value >> bit) & 1);
  };
  add(4, 4);
  add(text.length, countBits(version));
  text.forEach((byte) => add(byte, 8));
  const size = space(version);
  add(0, Math.min(4, size * 8 - bits.length));
  while (bits.length % 8) bits.push(0);
  const data = [];
  for (let i = 0; i < bits.length; i += 8) data.push(parseInt(bits.slice(i, i + 8).join(''), 2));
  for (let fill = 0xec; data.length < size; fill ^= 0xec ^ 0x11) data.push(fill);

  const count = BLOCKS[version - 1];
  const short = Math.floor(size / count);
  const longer = size % count;
  const blocks = [];
  for (let i = 0, at = 0; i < count; i++) {
    const length = short + (i >= count - longer ? 1 : 0);
    blocks.push(data.slice(at, (at += length)));
  }
  const checks = blocks.map((block) => checkBytes(block, CHECK[version - 1]));
  const weave = (lists) =>
    Array.from({ length: Math.max(...lists.map((list) => list.length)) }, (_, i) =>
      lists.filter((list) => i < list.length).map((list) => list[i]),
    ).flat();
  return [...weave(blocks), ...weave(checks)];
}

/* ---------- The picture ---------- */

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
  const step = Math.ceil((version * 4 + 4) / (count * 2 - 2)) * 2;
  return [6, ...Array.from({ length: count - 1 }, (_, i) => size - 7 - (count - 2 - i) * step)];
}

/** Puts bits behind a number that let a reader repair it. */
function withCheck(value, bits, divisor) {
  let rest = value;
  for (let i = 0; i < bits; i++) rest = (rest << 1) ^ ((rest >> (bits - 1)) * divisor);
  return (value << bits) | rest;
}

function draw(bytes, version, mask) {
  const size = version * 4 + 17;
  const dark = Array.from({ length: size }, () => Array(size).fill(false));
  const fixed = Array.from({ length: size }, () => Array(size).fill(false));
  const set = (x, y, on) => {
    if (x < 0 || y < 0 || x >= size || y >= size) return;
    dark[y][x] = Boolean(on);
    fixed[y][x] = true;
  };

  for (let i = 0; i < size; i++) {
    set(6, i, i % 2 === 0);
    set(i, 6, i % 2 === 0);
  }
  const rings = (x, y, radius, isDark) => {
    for (let dy = -radius; dy <= radius; dy++)
      for (let dx = -radius; dx <= radius; dx++)
        set(x + dx, y + dy, isDark(Math.max(Math.abs(dx), Math.abs(dy))));
  };
  for (const [x, y] of [
    [3, 3],
    [size - 4, 3],
    [3, size - 4],
  ])
    rings(x, y, 4, (ring) => ring !== 2 && ring !== 4);
  const marks = marksOf(version, size);
  const last = marks.length - 1;
  marks.forEach((x, i) =>
    marks.forEach((y, j) => {
      const isTaken = (i === 0 && (j === 0 || j === last)) || (i === last && j === 0);
      if (!isTaken) rings(x, y, 2, (ring) => ring !== 1);
    }),
  );

  // Level M is 0, so the first five bits are only the mask.
  const format = withCheck(mask, 10, 0x537) ^ 0x5412;
  const bit = (i) => (format >> i) & 1;
  for (let i = 0; i <= 5; i++) set(8, i, bit(i));
  set(8, 7, bit(6));
  set(8, 8, bit(7));
  set(7, 8, bit(8));
  for (let i = 9; i < 15; i++) set(14 - i, 8, bit(i));
  for (let i = 0; i < 8; i++) set(size - 1 - i, 8, bit(i));
  for (let i = 8; i < 15; i++) set(8, size - 15 + i, bit(i));
  set(8, size - 8, true);
  if (version > 6) {
    const about = withCheck(version, 12, 0x1f25);
    for (let i = 0; i < 18; i++) {
      const [a, b] = [size - 11 + (i % 3), Math.floor(i / 3)];
      set(a, b, (about >> i) & 1);
      set(b, a, (about >> i) & 1);
    }
  }

  // The bits go up and down in columns of two, from the right.
  let at = 0;
  for (let right = size - 1; right > 0; right -= 2) {
    if (right === 6) right = 5;
    for (let step = 0; step < size; step++) {
      const up = ((right + 1) & 2) === 0;
      const y = up ? size - 1 - step : step;
      for (const x of [right, right - 1]) {
        if (fixed[y][x]) continue;
        const value = at < bytes.length * 8 && (bytes[at >> 3] >> (7 - (at & 7))) & 1;
        at++;
        dark[y][x] = Boolean(value) !== (masks[mask](x, y) === 0);
      }
    }
  }
  return dark;
}

/** How hard a picture is to read: long lines, squares, false corners, and too much of one color. */
function trouble(dark) {
  const size = dark.length;
  let points = 0;
  const corner = [true, false, true, true, true, false, true];
  const look = (get) => {
    for (let i = 0; i < size; i++) {
      let run = 0;
      for (let j = 0; j < size; j++) {
        run = j && get(i, j) === get(i, j - 1) ? run + 1 : 1;
        if (run === 5) points += 3;
        else if (run > 5) points++;
        if (corner.every((value, k) => j + k < size && get(i, j + k) === value)) {
          const light = (from) =>
            [0, 1, 2, 3].every((k) => from + k < 0 || from + k >= size || !get(i, from + k));
          if (light(j - 4) || light(j + 7)) points += 40;
        }
      }
    }
  };
  look((i, j) => dark[i][j]);
  look((i, j) => dark[j][i]);
  for (let y = 1; y < size; y++)
    for (let x = 1; x < size; x++)
      if (
        dark[y][x] === dark[y - 1][x] &&
        dark[y][x] === dark[y][x - 1] &&
        dark[y][x] === dark[y - 1][x - 1]
      )
        points += 3;
  const share = dark.flat().filter(Boolean).length / size ** 2;
  return points + Math.floor(Math.abs(share - 0.5) * 20) * 10;
}

/** Rows of true for dark and false for light. */
export function qrModules(text) {
  const data = [...new TextEncoder().encode(text)];
  let version = 1;
  while (version <= 10 && 4 + countBits(version) + data.length * 8 > space(version) * 8) version++;
  if (version > 10) throw new Error('This text is too long for a QR code');
  const bytes = bytesOf(data, version);
  const all = masks.map((_, mask) => draw(bytes, version, mask));
  const points = all.map(trouble);
  return all[points.indexOf(Math.min(...points))];
}

/** A picture for the page. It stays dark on white, because some cameras read nothing else. */
export function qrCode(text, label) {
  const dark = qrModules(text);
  const size = dark.length + 8;
  const path = dark
    .flatMap((row, y) => row.map((on, x) => (on ? `M${x + 4} ${y + 4}h1v1h-1z` : '')))
    .join('');
  return `<svg class="qr" viewBox="0 0 ${size} ${size}" role="img" aria-label="${label}" shape-rendering="crispEdges"><path d="M0 0h${size}v${size}H0z" fill="#fff"/><path d="${path}" fill="#111"/></svg>`;
}

/** What a camera needs to join a Wi-Fi. */
export const wifiText = (name, password) => {
  const plain = (text) => text.replace(/[\\;,":]/g, '\\$&');
  return `WIFI:T:WPA;S:${plain(name)};P:${plain(password)};;`;
};
