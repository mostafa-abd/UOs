/** Background sounds, such as rain, and a voice that says the time. Neither does anything while it is off. */
import { registerActions } from '../core/actions.js';
import { t } from '../core/language.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { timeText } from '../core/region.js';
import { calmLoop, untilFull } from '../data/calm.js';
import { prepareSpeech, speak } from './speech.js';
import { renderWindow, windows } from './windows.js';

/* ---------- Background sounds ---------- */

const RATE = 22_050;
const SECONDS = 16;
/** What plays now. It is over with the session, so no computer starts with a noise. */
let playing = null;
export const isCalm = () => Boolean(playing);

const loudness = () => (prefs.calmLevel / 100) ** 2;

function play() {
  const context = new AudioContext();
  const loop = calmLoop(prefs.calmSound, RATE, SECONDS);
  const buffer = context.createBuffer(2, loop.length, RATE);
  // The other ear hears another part of it, so the sound is around and not in the middle.
  const half = loop.length / 2;
  buffer.getChannelData(0).set(loop);
  buffer.getChannelData(1).set(loop.subarray(half));
  buffer.getChannelData(1).set(loop.subarray(0, half), loop.length - half);
  const [source, level] = [context.createBufferSource(), context.createGain()];
  Object.assign(source, { buffer, loop: true });
  level.gain.setValueAtTime(0, context.currentTime);
  level.gain.linearRampToValueAtTime(loudness(), context.currentTime + 1);
  source.connect(level).connect(context.destination);
  source.start();
  playing = { context, level };
}

function stop() {
  const { context, level } = playing;
  playing = null;
  level.gain.setTargetAtTime(0, context.currentTime, 0.1);
  setTimeout(() => context.close().catch(() => {}), 500);
}

function toggle() {
  if (playing) stop();
  else play();
  if (windows.has('settings')) renderWindow('settings');
}

/* ---------- The time, spoken ---------- */

/** A computer that slept in between would say it too late. */
const LATE = 30_000;
let timer;

function wait() {
  clearTimeout(timer);
  const minutes = Number(prefs.sayTime);
  if (!minutes) return;
  const due = Date.now() + untilFull(minutes);
  timer = setTimeout(() => {
    if (!prefs.focus && Date.now() - due < LATE) speak(t(`It is ${timeText(new Date())}.`));
    wait();
  }, due - Date.now());
}

export function initCalm() {
  registerActions({ 'calm:toggle': toggle });
  onPrefChange(async (key) => {
    if (key === 'calmLevel' && playing)
      playing.level.gain.setTargetAtTime(loudness(), playing.context.currentTime, 0.05);
    if (key === 'calmSound' && playing) {
      stop();
      play();
    }
    if (key !== 'sayTime') return;
    wait();
    if (prefs.sayTime) await prepareSpeech();
  });
  wait();
}
