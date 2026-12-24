/**
 * What plays on this computer. Our own player is a program beside the page: it shows films in a
 * window, and it plays the songs of the Music app without one. Other apps tell what they play too.
 */
import { call, onSystem, system } from '../core/system.js';

const QUIET = { open: false, window: false };
let own = QUIET;
let other = null;
/** When the player told about itself last. It only tells about changes, not about each second. */
let heard = 0;
const listeners = [];

/** Our player: { open, kind: 'music' or 'video', name, title, artist, paused, duration, list, … } */
export const ownPlayer = () => own;
export const onPlaying = (listener) => listeners.push(listener);
const tell = () => listeners.forEach((listener) => listener());

/** The second that plays now. */
export function position(now = performance.now()) {
  if (!own.open) return 0;
  const since = own.paused ? 0 : ((now - heard) / 1000) * own.speed;
  return Math.min(own.position + since, own.duration || Infinity);
}

const plainName = (name) =>
  name
    ?.split('/')
    .at(-1)
    .replace(/\.[^.]+$/, '');

/** What the Control Center shows: our player first, then the other apps. Null when all is quiet. */
export function whatPlays() {
  if (own.open) {
    const title = own.title || plainName(own.name) || 'Player';
    return { title, playing: !own.paused, kind: own.kind };
  }
  return other && { title: other.title, playing: !other.paused, kind: 'other' };
}

export const act = (id) => call('player.run', id);
export const seek = (seconds) => call('player.seek', seconds);
/** Plays files of the user, beginning with the one at `at`. */
export const queue = (paths, at = 0, inWindow = false) => call('player.queue', paths, at, inWindow);
/** 'play-pause', 'next', 'previous' or 'stop', for whatever plays. */
export const actAnywhere = (what) => call('playing.act', what);

function hear(state) {
  own = state?.open ? state : QUIET;
  heard = performance.now();
  tell();
}

if (system) {
  onSystem('player', hear);
  onSystem('playing', (state) => {
    other = state;
    tell();
  });
  // The page can start again while a song plays.
  call('player.state').then(hear, () => {});
}
