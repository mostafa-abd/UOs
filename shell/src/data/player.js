/**
 * What plays on this computer. Our own player is a program beside the page: it shows films in a
 * window, and it plays the songs of the Music app without one. Other apps tell what they play too.
 */
import { call, onSystem, system } from '../core/system.js';
import { sampleSeconds } from './demo.js';
import { pretendPlayer } from './pretend-player.js';

const QUIET = { open: false, window: false };
let own = QUIET;
let other = null;
/** When the player told about itself last. It only tells about changes, not about each second. */
let heard = 0;
const listeners = [];
const leavers = [];

/**
 * Our player: { open, kind: 'music' or 'video', name, title, artist, paused, duration, … }. `list`
 * is what plays after each other. Of a long one it is a part: `from` is its first place, `at` the
 * place of now, both beginning with 1, and `count` says how many there are.
 */
export const ownPlayer = () => own;
export const onPlaying = (listener) => listeners.push(listener);
/** Hears (path, seconds that were reached, seconds of all) when a song ends or another one begins. */
export const onLeft = (listener) => leavers.push(listener);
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

const ask = system ? call : pretendPlayer((state) => hear(state), sampleSeconds);

export const act = (id) => ask('player.run', id);
export const seek = (seconds) => ask('player.seek', seconds);
/**
 * Plays files of the user, beginning with the one at `at`. `more` is { shuffle, repeat } where that
 * is not to stay as it was.
 */
export const queue = (paths, at = 0, inWindow = false, more = {}) =>
  ask('player.queue', paths, at, inWindow, more);
/** Puts files right after what plays, or at the end of the list. */
export const enqueue = (paths, isNext = false) => ask('player.add', paths, isNext);
/** 'play', 'move' or 'remove' one of the list. The places begin with 0. */
export const changeQueue = (what, from, to = 0) => ask('player.list', what, from, to);
/** 'off', 'all' or 'one'. */
export const repeatAs = (how) => ask('player.repeat', how);
/** 'play-pause', 'next', 'previous' or 'stop', for whatever plays. */
export const actAnywhere = (what) => ask('playing.act', what);

function hear(state) {
  const [name, reached, duration] = [own.open && own.name, position(), own.duration];
  own = state?.open ? state : QUIET;
  heard = performance.now();
  // A song that is repeated begins again under the same name.
  if (name && (own.name !== name || (own.position < 3 && reached > duration - 3)))
    leavers.forEach((listener) => listener(name, reached, duration));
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
