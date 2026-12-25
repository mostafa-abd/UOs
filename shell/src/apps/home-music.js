/**
 * The music in the Music folder of the user. The player of the system plays it, without a window,
 * so it knows every kind of file and goes on when this window closes. The samples are in music.js.
 */
import { $, esc, on } from '../core/dom.js';
import { call } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { library } from '../data/library.js';
import {
  act,
  actAnywhere,
  onPlaying,
  ownPlayer,
  position,
  queue,
  seek,
  whatPlays,
} from '../data/player.js';
import { albumsOf, clockTime, trackOf } from '../data/tracks.js';
import { notify } from '../shell/notifications.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const GRAY = ['#9aa0ac', '#4a4f5a'];
const FILM = ['#c58bff', '#5a24dc'];

export function homeMusic({ cover, change, state }) {
  const view = { open: null };
  let albums = [];
  /** The song that plays, or null. A film in the player is none. */
  let song = null;

  const songs = library('Music', 'audio', () => {
    albums = albumsOf(songs.state.items.map(({ path }) => path));
    if (!albums.some(({ id }) => id === view.open)) view.open = null;
    follow();
  });

  const all = () => albums.flatMap(({ tracks }) => tracks);
  const albumOf = (path) =>
    albums.find(({ tracks }) => tracks.some((track) => track.path === path));

  /* ---------- Playing ---------- */

  /** Puts together what is shown here and in Control Center, after each change of the player. */
  function follow() {
    const player = ownPlayer();
    const now = whatPlays();
    song = player.open && player.kind === 'music' && player.name ? trackOf(player.name) : null;
    if (song && player.title) Object.assign(song, { name: player.title, artist: player.artist });
    const colors = song
      ? (albumOf(song.path)?.colors ?? GRAY)
      : now?.kind === 'video'
        ? FILM
        : GRAY;
    // Control Center puts these words into its markup as they are.
    change({
      album: now && { name: esc(now.title), colors },
      playing: Boolean(now?.playing),
      mine: Boolean(song && now?.playing),
    });
  }

  const failed = (error) => notify('music', 'Music', error.message);

  function start(tracks, track = tracks[0]) {
    if (!track) return;
    const paths = tracks.map(({ path }) => path);
    queue(paths, paths.indexOf(track.path)).catch(failed);
  }

  async function toggle() {
    if (song) return act('play-pause').catch(failed);
    await songs.need();
    start(albums.find(({ id }) => id === view.open)?.tracks ?? all());
  }

  const step = (direction) => song && act(direction < 0 ? 'previous' : 'next').catch(failed);

  let clock = null;
  /** Moves only the bar, because a new drawing every second would be waste. */
  function drawTime() {
    const bar = $('[data-music-seek]');
    if (!bar || !song) return clearInterval(clock);
    const { duration } = ownPlayer();
    if (!bar.matches(':active')) bar.value = duration ? (position() / duration) * 1000 : 0;
    bar.style.setProperty('--value', `${bar.value / 10}%`);
    $('[data-music-time]').textContent = `${clockTime(position())} / ${clockTime(duration)}`;
  }

  /** The bar only moves while somebody can see it. */
  function keepTime() {
    clearInterval(clock);
    if (state.mine && !document.hidden) clock = setInterval(drawTime, 500);
  }

  /* ---------- Drawing ---------- */

  function row(track, action = 'music:song') {
    const isNow = track.path === song?.path;
    return `<button class="song ${isNow ? 'playing' : ''}" ${on(action, track.path)}>${symbol(isNow && state.mine ? 'volume' : 'note')}<span>${esc(track.name)}</span><small>${esc(track.artist)}</small></button>`;
  }

  function body() {
    if (songs.state.error) return `<p class="empty">${esc(songs.state.error)}</p>`;
    if (!songs.state.loaded) return '<p class="empty">Looking for music…</p>';
    if (!albums.length)
      return `<div class="empty-library">${symbol('note', 1.4)}<h2>No Music Yet</h2><p>Put songs into the Music folder and they show up here. A folder of songs becomes an album.</p><button class="text-button" ${on('files:go', 'music')}>Open the Music Folder</button></div>`;
    const album = albums.find(({ id }) => id === view.open);
    if (album)
      return `<header class="album-head">${cover(album)}<div><h2>${esc(album.name)}</h2><p>${esc(album.artist)}</p><button class="text-button" ${on('music:play', album.id)}>Play</button></div></header><div class="songs">${album.tracks.map((track) => row(track)).join('')}</div>`;
    if (view.open === 'songs/')
      return `<div class="songs">${albums.flatMap(({ tracks }) => tracks.map((track) => row(track, 'music:any'))).join('')}</div>`;
    return `<div class="albums">${albums
      .map(
        (a) =>
          `<button ${on('music:album', a.id)}>${cover(a)}<b>${esc(a.name)}</b><small>${esc(a.artist)}</small></button>`,
      )
      .join('')}</div>`;
  }

  function footer() {
    const playing = state.mine;
    const { duration } = ownPlayer();
    const done = song && duration ? (position() / duration) * 1000 : 0;
    const about = song
      ? `${cover(albumOf(song.path) ?? { colors: GRAY })}<span><b>${esc(song.name)}</b><small data-music-time>${clockTime(position())} / ${clockTime(duration)}</small><input type="range" min="0" max="1000" value="${done}" style="--value:${done / 10}%" data-music-seek aria-label="Position in the song"></span>`
      : '<span><b>Not Playing</b></span>';
    return `<div class="player-bar glass thick">
      <button ${on('music:step', -1)} aria-label="Previous">${symbol('prev', 1)}</button>
      <button ${on('music:toggle')} aria-label="${playing ? 'Pause' : 'Play'}">${symbol(playing ? 'pause' : 'play', playing ? 3.6 : 1)}</button>
      <button ${on('music:step', 1)} aria-label="Next">${symbol('next', 1)}</button>
      ${about}${song ? `<button ${on('music:large')} aria-label="Show lyrics and the equalizer in Player" title="Lyrics and equalizer">${symbol('max', 2)}</button>` : ''}</div>`;
  }

  function render() {
    songs.need();
    keepTime();
    const entry = (value, name, icon) => ({
      action: 'music:album',
      value,
      name,
      icon: symbol(icon),
      selected: (view.open ?? '') === value,
    });
    const album = albums.find(({ id }) => id === view.open);
    return {
      className: 'music',
      title: album ? esc(album.name) : view.open === 'songs/' ? 'Songs' : 'Albums',
      leading: album
        ? toolGroup([{ action: 'music:album', label: 'Back', icon: 'back', way: 'back' }])
        : '',
      sidebar: sidebarNav(
        navGroup('', [entry('', 'Albums', 'album'), entry('songs/', 'Songs', 'note')]) +
          (albums.length
            ? navGroup(
                'Folders',
                albums.map(({ id, name }) => entry(id, name, 'album')),
              )
            : ''),
      ),
      body: body(),
      footer: footer(),
    };
  }

  songs.follow();
  onPlaying(follow);
  document.addEventListener('visibilitychange', keepTime);
  document.addEventListener('input', ({ target }) => {
    if (target.matches('[data-music-seek]')) drawTime();
  });
  document.addEventListener('change', ({ target }) => {
    if (!target.matches('[data-music-seek]') || !song) return;
    seek((target.value / 1000) * ownPlayer().duration).catch(failed);
  });

  return {
    render,
    actions: {
      'music:home': () => {},
      'music:album': (id) => {
        view.open = id || null;
        renderWindow('music');
      },
      'music:play': (id) => start(albums.find((album) => album.id === id)?.tracks ?? []),
      'music:song': (path) => start(albumOf(path)?.tracks ?? [], trackOf(path)),
      'music:any': (path) => start(all(), trackOf(path)),
      'music:toggle': toggle,
      'music:step': (direction) => step(Number(direction)),
      /** The cover, the words of the song and the equalizer are in the window of the player. */
      'music:large': () => call('player.show').catch(failed),
      'playing:toggle': () => (state.album ? actAnywhere('play-pause').catch(failed) : toggle()),
      'playing:step': (direction) =>
        state.album && actAnywhere(Number(direction) < 0 ? 'previous' : 'next').catch(failed),
      /** The disk with this path is leaving. */
      'music:leave': (path) => {
        if (ownPlayer().name?.startsWith(`${path}/`)) act('stop').catch(() => {});
      },
      /** A song from any folder, opened in Files. */
      'music:open': (path) => {
        openWindow('music');
        start(albumOf(path)?.tracks ?? [trackOf(path)], trackOf(path));
      },
    },
  };
}
