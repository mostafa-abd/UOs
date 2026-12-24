import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { albums } from '../data/demo.js';
import { item } from '../shell/menu.js';
import { renderWindow } from '../shell/windows.js';
import { homeMusic } from './home-music.js';
import { demoNote, navGroup, sidebarNav } from './ui.js';

const state = { album: null, playing: false };
const listeners = [];

export const nowPlaying = () => state;
export const onMusicChange = (listener) => listeners.push(listener);

function change(next) {
  Object.assign(state, next);
  renderWindow('music');
  listeners.forEach((listener) => listener());
}

const cover = (album) =>
  `<span class="cover" style="--a:${album.colors[0]};--b:${album.colors[1]}"></span>`;

/** On Universal OS itself the player plays the music of the user. */
const real = system && homeMusic({ cover, change, state });

function render() {
  const { album, playing } = state;
  return {
    className: 'music',
    title: 'Home',
    sidebar: sidebarNav(
      navGroup('', [
        { action: 'music:home', value: '', name: 'Home', icon: symbol('home'), selected: true },
      ]) +
        navGroup(
          'Playlists',
          albums.slice(0, 3).map((a) => ({
            action: 'music:play',
            value: a.id,
            name: a.name,
            icon: symbol('note'),
          })),
        ),
    ),
    body: `<h2>Top Picks for You</h2><div class="albums">${albums
      .map(
        (a) =>
          `<button ${on('music:play', a.id)}>${cover(a)}<b>${a.name}</b><small>${a.artist}</small></button>`,
      )
      .join('')}</div>${demoNote('Sample albums. The player makes no sound in this prototype.')}`,
    footer: `<div class="player-bar glass thick">
      <button ${on('music:step', -1)} aria-label="Previous">${symbol('prev', 1)}</button>
      <button ${on('music:toggle')} aria-label="${playing ? 'Pause' : 'Play'}">${symbol(playing ? 'pause' : 'play', playing ? 3.6 : 1)}</button>
      <button ${on('music:step', 1)} aria-label="Next">${symbol('next', 1)}</button>
      ${album ? `${cover(album)}<span><b>${album.name}</b><small>${album.artist}</small></span>` : '<span><b>Not Playing</b></span>'}</div>`,
  };
}

function step(direction) {
  const index = albums.indexOf(state.album);
  change({ album: albums.at((index + Number(direction)) % albums.length), playing: true });
}

/** On Universal OS, a film or another app can be what plays. */
const isOn = () => state.mine ?? state.playing;

const menus = () => ({
  afterView: {
    Controls:
      item(isOn() ? 'Pause' : 'Play', 'music:toggle', '', {
        icon: isOn() ? 'pause' : 'play',
      }) +
      item('Next', 'music:step', '1', { keys: '⌘→' }) +
      item('Previous', 'music:step', '-1', { keys: '⌘←' }),
  },
});

const samples = {
  'music:home': () => {},
  'music:play': (id) => change({ album: albums.find((album) => album.id === id), playing: true }),
  'music:toggle': () => change({ album: state.album ?? albums[0], playing: !state.playing }),
  'music:step': step,
  'playing:toggle': () => samples['music:toggle'](),
  'playing:step': step,
};

export const music = {
  render: real ? real.render : render,
  menus,
  init: () => registerActions(real ? real.actions : samples),
};
