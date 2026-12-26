/**
 * The player for films and music. On Universal OS it is a program of its own, see player/ in the
 * repository. In a browser this window shows how it looks, with a picture instead of a film.
 */
import { registerActions } from '../core/actions.js';
import { $, on } from '../core/dom.js';
import { call } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { thumbnail } from '../art/wallpapers.js';
import { clockTime } from '../data/tracks.js';
import { item } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { demoNote } from './ui.js';

const LENGTH = 754;
const state = { playing: false, second: 201, volume: 70 };
let clock = null;

/** Moves only the time line. The clock stops with the window. */
function drawTime() {
  const bar = $('[data-player-seek]');
  if (!bar) return pause();
  bar.value = state.second;
  bar.style.setProperty('--value', `${(state.second / LENGTH) * 100}%`);
  $('[data-player-time]').textContent = clockTime(state.second);
  $('[data-player-left]').textContent = `-${clockTime(LENGTH - state.second)}`;
}

function pause() {
  clearInterval(clock);
  state.playing = false;
}

function toggle() {
  if (state.playing) pause();
  else {
    state.playing = true;
    clock = setInterval(() => {
      state.second = (state.second + 1) % LENGTH;
      drawTime();
    }, 1000);
  }
  renderWindow('player');
}

function step(seconds) {
  state.second = Math.min(LENGTH, Math.max(0, state.second + Number(seconds)));
  drawTime();
}

const button = (action, value, label, icon, weight = 2) =>
  `<button ${on(action, value)} aria-label="${label}" title="${label}">${symbol(icon, weight)}</button>`;

function render() {
  const { playing, second, volume } = state;
  const at = (second / LENGTH) * 100;
  return {
    className: 'cinema',
    title: 'The Dunes',
    body: `<div class="cinema-picture ${playing ? 'moving' : ''}" style="background-image:url(${thumbnail('dunes', true)})"></div>
      ${demoNote('This is a sample. On Universal OS, this player opens your films and music.')}
      <div class="cinema-controls glass thick"><div>
        <label>${symbol('volume', 2)}<input type="range" min="0" max="100" value="${volume}" style="--value:${volume}%" data-player-volume aria-label="Volume"></label>
        <span>${button('player:step', -10, 'Back 10 seconds', 'back', 2.4)}
        ${button('player:toggle', '', playing ? 'Pause' : 'Play', playing ? 'pause' : 'play', playing ? 3.6 : 1)}
        ${button('player:step', 10, 'Forward 10 seconds', 'forward', 2.4)}</span>
        <span>${button('window:zoom', 'player', 'Full screen', 'max', 2.2)}</span></div>
      <div><small data-player-time>${clockTime(second)}</small><input type="range" min="0" max="${LENGTH}" value="${second}" style="--value:${at}%" data-player-seek aria-label="Position in the film"><small data-player-left>-${clockTime(LENGTH - second)}</small></div></div>`,
  };
}

const menus = () => ({
  afterView: {
    Playback:
      item(state.playing ? 'Pause' : 'Play', 'player:toggle') +
      item('Back 10 Seconds', 'player:step', '-10', { keys: '⌘←' }) +
      item('Forward 10 Seconds', 'player:step', '10', { keys: '⌘→' }),
  },
});

export const player = {
  render,
  menus,
  init() {
    registerActions({
      'player:toggle': toggle,
      'player:step': step,
      /** An action of the real player, by its name in player/actions.lua. */
      'player:run': (id) =>
        call('player.run', id).catch((error) => notify('player', 'Player', error.message)),
    });
    document.addEventListener('input', ({ target }) => {
      if (target.matches('[data-player-seek]')) step(target.value - state.second);
      if (!target.matches('[data-player-volume]')) return;
      state.volume = target.value;
      target.style.setProperty('--value', `${target.value}%`);
    });
  },
};
