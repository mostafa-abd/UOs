/** Widgets that show something of the user: a note, a picture, and what is playing. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { isFresh } from '../core/fresh.js';
import { t } from '../core/language.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { thumbnail } from '../art/wallpapers.js';
import { nowPlaying, onMusicChange } from '../data/now-playing.js';
import { isAppLocked, locksAreKnown } from '../data/app-locks.js';
import { fileUrl, findHome } from '../data/home-files.js';
import { byDate, wordsOf } from '../data/notes.js';

const HOUR = 3_600_000;
const isShown = (id) => prefs.widgets.includes(id);

const closedWidget = (id, name) =>
  `<button class="widget closed-widget" ${on('window:open', id)} aria-label="${name}"><b>${name}</b><span>${isAppLocked(id) ? `${symbol('lock')}Locked` : ''}</span></button>`;

/* ---------- Notes ---------- */

/** The note that was changed last. One with a password, or that was deleted, is not for the desktop. */
const lastNote = () => byDate(prefs.notes).find((note) => !note.deleted && !note.locked);
const isClosed = (id) => isAppLocked(id) || !locksAreKnown();

function notesWidget() {
  if (isClosed('notes')) return closedWidget('notes', 'Notes');
  const note = lastNote();
  const [title, ...rest] = note ? wordsOf(note) : [];
  const text = title
    ? `<strong dir="auto">${esc(title)}</strong><span dir="auto">${esc(rest.join(' '))}</span>`
    : '<span>No notes yet</span>';
  return `<button class="widget notes-widget" ${on('widgets:note', note?.id ?? '')} aria-label="Notes"><b>Notes</b>${text}</button>`;
}

/* ---------- Photos ---------- */

const photo = { path: '', time: 0 };

/** Another picture every hour. The folder is read only while the widget is on the desktop. */
async function nextPhoto(redraw) {
  if (!system || !isShown('photos') || isFresh(photo.time, HOUR)) return;
  photo.time = Date.now();
  const [found] = await Promise.all([call('files.collect', 'Pictures', 'picture'), findHome()]);
  photo.path = found[Math.floor(Math.random() * found.length)]?.path ?? '';
  redraw();
}

function photosWidget() {
  if (isClosed('photos')) return closedWidget('photos', 'Photos');
  const address = system ? photo.path && fileUrl(photo.path) : thumbnail('bloom');
  const open = photo.path ? on('photos:open', photo.path) : on('window:open', 'photos');
  return `<button class="widget photos-widget" ${open} aria-label="Photos">${address ? `<img src="${esc(address)}" alt="" decoding="async">` : '<b>Photos</b><span>Pictures from your Pictures folder appear here</span>'}</button>`;
}

/* ---------- Music ---------- */

function musicWidget() {
  const { album, playing } = nowPlaying();
  const colors = album ? `style="--a:${album.colors[0]};--b:${album.colors[1]}"` : '';
  const press = (action, value, name, icon, weight) =>
    `<button ${on(action, value)} aria-label="${name}">${symbol(icon, weight)}</button>`;
  return `<div class="widget music-widget"><button ${on('window:open', 'music')} aria-label="Music"><span class="cover" ${colors}></span><b dir="auto">${esc(album?.name ?? t('Not Playing'))}</b></button><div>${
    press('playing:step', '-1', 'Previous', 'prev', 1) +
    press(
      'playing:toggle',
      '',
      playing ? 'Pause' : 'Play',
      ...(playing ? ['pause', 3.4] : ['play', 1]),
    ) +
    press('playing:step', '1', 'Next', 'next', 1)
  }</div></div>`;
}

export const moreWidgets = {
  notes: ['Notes', notesWidget],
  photos: ['Photos', photosWidget],
  music: ['Music', musicWidget],
};

export function initMoreWidgets(redraw) {
  registerActions({
    'widgets:note': (id) => {
      if (!id) return runAction('notes:new');
      runAction('window:open', 'notes');
      runAction('notes:open', id);
    },
  });
  const look = () => nextPhoto(redraw).catch(() => {});
  onMusicChange(() => isShown('music') && redraw());
  onPrefChange((key) => {
    if (key === 'widgets') look();
    // Only the text, so that typing in a window costs nothing here.
    if (key !== 'notes' || !isShown('notes')) return;
    const old = $('#widgets .notes-widget');
    if (old) old.outerHTML = notesWidget();
  });
  setInterval(look, HOUR / 6);
  setTimeout(look, 3000);
}
