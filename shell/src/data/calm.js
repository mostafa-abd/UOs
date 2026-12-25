/** Sounds that cover others, without a page. They are worked out here, so nothing has to be downloaded. */

export const calmSounds = [
  ['soft', 'Soft noise'],
  ['deep', 'Deep noise'],
  ['rain', 'Rain'],
  ['sea', 'Sea'],
];

/** Every octave is as loud as the next one, after Paul Kellet. */
function softNoise(random) {
  let [low, middle, high] = [0, 0, 0];
  return () => {
    const white = random() * 2 - 1;
    low = 0.99765 * low + white * 0.099046;
    middle = 0.963 * middle + white * 0.2965164;
    high = 0.57 * high + white * 1.0526913;
    return (low + middle + high + white * 0.1848) * 0.13;
  };
}

/** Mostly the low part of it, like a plane from inside. */
function deepNoise(random) {
  let level = 0;
  return () => {
    level = (level + 0.02 * (random() * 2 - 1)) / 1.02;
    return level * 3;
  };
}

/** A quiet hiss with single drops on it. */
function rain(random, rate) {
  const noise = softNoise(random);
  const fade = Math.exp(-1 / (rate * 0.004));
  let [before, drop] = [0, 0];
  return () => {
    const now = noise();
    const hiss = now - before * 0.7;
    before = now;
    drop *= fade;
    if (random() < 40 / rate) drop = 0.05 + random() ** 4 * 0.5;
    return hiss * 0.8 + drop * (random() * 2 - 1);
  };
}

/** Two waves in the time of the loop. Each one comes faster than it goes. */
function sea(random, _, length) {
  const noise = softNoise(random);
  const wave = (at) => {
    const part = ((at * 2) / length) % 1;
    return part < 0.35
      ? Math.sin((part / 0.35) * (Math.PI / 2))
      : Math.cos(((part - 0.35) / 0.65) * (Math.PI / 2));
  };
  return (at) => noise() * (0.18 + 1.1 * wave(at) ** 2);
}

const makers = { soft: softNoise, deep: deepNoise, rain, sea };

/** One loop of a sound. Its end goes over into its beginning, so nobody hears where it is. */
export function calmLoop(kind, rate, seconds, random = Math.random) {
  const length = Math.round(rate * seconds);
  const seam = Math.round(rate * 0.5);
  const next = makers[kind](random, rate, length);
  const loop = new Float32Array(length);
  for (let at = 0; at < length + seam; at += 1) {
    const value = next(at);
    if (at < length) loop[at] = value;
    else {
      const part = (at - length) / seam;
      loop[at - length] = loop[at - length] * Math.sqrt(part) + value * Math.sqrt(1 - part);
    }
  }
  return loop.map((value) => Math.max(-1, Math.min(1, value)));
}

/** Milliseconds until the clock shows a full part of the hour, such as each 15 minutes. */
export function untilFull(minutes, now = new Date()) {
  const passed =
    (now.getMinutes() % minutes) * 60_000 + now.getSeconds() * 1000 + now.getMilliseconds();
  return minutes * 60_000 - passed;
}
