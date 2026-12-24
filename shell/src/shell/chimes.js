/** The sounds of the shell. They are made here, so no recording of anybody is needed. */
let studio = null;
let end;

/** The sound card can rest again soon after a sound. */
function open(seconds) {
  studio ??= new AudioContext();
  clearTimeout(end);
  end = setTimeout(
    () => {
      studio.close().catch(() => {});
      studio = null;
    },
    seconds * 1000 + 400,
  );
  return studio;
}

/** One tone of a small bell: it is there at once and fades away. */
function strike(sound, pitch, start, length, loud) {
  for (const [part, share] of [
    [1, 1],
    [2.76, 0.22],
    [5.4, 0.07],
  ]) {
    const [tone, level] = [sound.createOscillator(), sound.createGain()];
    tone.frequency.value = pitch * part;
    const at = sound.currentTime + start;
    level.gain.setValueAtTime(0, at);
    level.gain.linearRampToValueAtTime(loud * share, at + 0.006);
    level.gain.exponentialRampToValueAtTime(0.0001, at + length / part ** 0.5);
    tone.connect(level).connect(sound.destination);
    tone.start(at);
    tone.stop(at + length);
  }
}

export function chime() {
  const sound = open(1);
  strike(sound, 1174.66, 0.02, 0.5, 0.09);
  strike(sound, 1760, 0.12, 0.75, 0.08);
}

/** Two short breaths of noise, as the leaves of a camera close and open. */
export function click() {
  const sound = open(0.4);
  const noise = sound.createBuffer(1, sound.sampleRate * 0.05, sound.sampleRate);
  const dots = noise.getChannelData(0);
  for (let at = 0; at < dots.length; at++)
    dots[at] = (Math.random() * 2 - 1) * (1 - at / dots.length) ** 4;
  for (const [start, loud, pitch] of [
    [0.01, 0.35, 2600],
    [0.085, 0.22, 1700],
  ]) {
    const [source, level, filter] = [
      sound.createBufferSource(),
      sound.createGain(),
      sound.createBiquadFilter(),
    ];
    source.buffer = noise;
    level.gain.value = loud;
    Object.assign(filter, { type: 'bandpass' }).frequency.value = pitch;
    source.connect(filter).connect(level).connect(sound.destination);
    source.start(sound.currentTime + start);
  }
}

/** A tick for each second of waiting. */
export const tick = () => strike(open(0.3), 880, 0, 0.12, 0.05);
