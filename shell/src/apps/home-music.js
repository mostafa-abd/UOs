/** Plays the music in the Music folder of the user. The samples are in music.js. */
import { $, esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { fileUrl, findHome } from '../data/home-files.js';
import { library } from '../data/library.js';
import { albumsOf, clockTime, trackOf } from '../data/tracks.js';
import { notify } from '../shell/notifications.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

export function homeMusic({ cover, change, state }) {
  /** `queue` holds the songs that play one after the other. */
  const view = { open: null, queue: [], track: null };
  let albums = [];
  // The volume belongs to the whole system, so the player always plays at its full one.
  const player = new Audio();

  const songs = library('Music', 'audio', () => {
    albums = albumsOf(songs.state.items.map(({ path }) => path));
    if (!albums.some(({ id }) => id === view.open)) view.open = null;
    renderWindow('music');
  });

  const all = () => albums.flatMap(({ tracks }) => tracks);

  /* ---------- Playing ---------- */

  async function play(track) {
    await findHome();
    view.track = track;
    player.src = fileUrl(track.path);
    // Control Center puts these words into its markup as they are.
    const { colors } = albums.find(({ id }) => id === track.folder) ?? {
      colors: ['#9aa0ac', '#4a4f5a'],
    };
    change({ album: { name: esc(track.name), colors } });
    // A failure is told by the 'error' event below. Being replaced by the next song is none.
    player.play().catch(() => {});
  }

  function stop() {
    player.removeAttribute('src');
    player.load();
    view.track = null;
    change({ album: null, playing: false });
  }

  function start(queue, track = queue[0]) {
    if (!track) return;
    view.queue = queue;
    play(track);
  }

  function step(direction, byItself = false) {
    const { queue, track } = view;
    if (!track) return start(all());
    // Like every player: back goes to the beginning of the song first.
    if (direction < 0 && player.currentTime > 3) return void (player.currentTime = 0);
    const index = queue.findIndex(({ path }) => path === track.path) + direction;
    if (byItself && index >= queue.length) return stop();
    play(queue.at(index % queue.length));
  }

  async function toggle() {
    if (!view.track) {
      await songs.need();
      return start(albums.find(({ id }) => id === view.open)?.tracks ?? all());
    }
    if (player.paused) player.play().catch(() => {});
    else player.pause();
  }

  /** Moves only the bar, because a new drawing four times a second would be waste. */
  function drawTime() {
    const bar = $('[data-music-seek]');
    if (!bar) return;
    const { currentTime, duration } = player;
    const done = duration ? (currentTime / duration) * 1000 : 0;
    if (!bar.matches(':active')) bar.value = done;
    bar.style.setProperty('--value', `${bar.value / 10}%`);
    $('[data-music-time]').textContent = `${clockTime(currentTime)} / ${clockTime(duration)}`;
  }

  player.addEventListener('play', () => change({ playing: true }));
  player.addEventListener('pause', () => view.track && change({ playing: false }));
  player.addEventListener('timeupdate', drawTime);
  player.addEventListener('durationchange', drawTime);
  player.addEventListener('ended', () => step(1, true));
  player.addEventListener('error', () => {
    if (!view.track) return;
    notify('music', view.track.name, 'This song cannot be played here.');
    stop();
  });

  /* ---------- Drawing ---------- */

  const song = (track, action = 'music:song') =>
    `<button class="song ${track.path === view.track?.path ? 'playing' : ''}" ${on(action, track.path)}>${symbol(track.path === view.track?.path && state.playing ? 'volume' : 'note')}<span>${esc(track.name)}</span><small>${esc(track.artist)}</small></button>`;

  function body() {
    if (songs.state.error) return `<p class="empty">${esc(songs.state.error)}</p>`;
    if (!songs.state.loaded) return '<p class="empty">Looking for music…</p>';
    if (!albums.length)
      return `<div class="empty-library">${symbol('note', 1.4)}<h2>No Music Yet</h2><p>Put songs into the Music folder and they show up here. A folder of songs becomes an album.</p><button class="text-button" ${on('files:go', 'music')}>Open the Music Folder</button></div>`;
    const album = albums.find(({ id }) => id === view.open);
    if (album)
      return `<header class="album-head">${cover(album)}<div><h2>${esc(album.name)}</h2><p>${esc(album.artist)}</p><button class="text-button" ${on('music:play', album.id)}>Play</button></div></header><div class="songs">${album.tracks.map((track) => song(track)).join('')}</div>`;
    if (view.open === 'songs/')
      return `<div class="songs">${albums.flatMap(({ tracks }) => tracks.map((track) => song(track, 'music:any'))).join('')}</div>`;
    return `<div class="albums">${albums
      .map(
        (a) =>
          `<button ${on('music:album', a.id)}>${cover(a)}<b>${esc(a.name)}</b><small>${esc(a.artist)}</small></button>`,
      )
      .join('')}</div>`;
  }

  function footer() {
    const { album, playing } = state;
    const { currentTime, duration } = player;
    const done = duration ? (currentTime / duration) * 1000 : 0;
    return `<div class="player-bar glass thick">
      <button ${on('music:step', -1)} aria-label="Previous">${symbol('prev', 1)}</button>
      <button ${on('music:toggle')} aria-label="${playing ? 'Pause' : 'Play'}">${symbol(playing ? 'pause' : 'play', playing ? 3.6 : 1)}</button>
      <button ${on('music:step', 1)} aria-label="Next">${symbol('next', 1)}</button>
      ${album ? cover(album) : ''}<span><b>${album?.name ?? 'Not Playing'}</b>${
        album
          ? `<input type="range" min="0" max="1000" value="${done}" style="--value:${done / 10}%" data-music-seek aria-label="Position in the song"><small data-music-time>${clockTime(currentTime)} / ${clockTime(duration)}</small>`
          : ''
      }</span></div>`;
  }

  function render() {
    songs.need();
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
      leading: album ? toolGroup([{ action: 'music:album', label: 'Back', icon: 'back' }]) : '',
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
  document.addEventListener('input', ({ target }) => {
    if (!target.matches('[data-music-seek]') || !player.duration) return;
    player.currentTime = (target.value / 1000) * player.duration;
    drawTime();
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
      'music:song': (path) => {
        const { tracks } = albums.find((album) => album.tracks.some((t) => t.path === path)) ?? {};
        if (tracks)
          start(
            tracks,
            tracks.find((track) => track.path === path),
          );
      },
      'music:any': (path) =>
        start(
          all(),
          all().find((track) => track.path === path),
        ),
      'music:toggle': toggle,
      'music:step': (direction) => step(Number(direction)),
      /** The disk with this path is leaving. */
      'music:leave': (path) => {
        if (view.track?.path.startsWith(`${path}/`)) stop();
      },
      /** A song from any folder, opened in Files. */
      'music:open': (path) => {
        openWindow('music');
        start([trackOf(path)]);
      },
    },
  };
}
