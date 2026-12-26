/**
 * Dragging in Music: songs into a playlist of the sidebar, to another place in the open playlist, and
 * into what plays next. Files and folders that are dragged in Files are taken the same way.
 */
import { $, $$, esc } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { swallowClick, takers } from './file-drag.js';
import { HEIGHT, rowAt } from './music-rows.js';

let app = null;
let marked = null;

const LINKS = '.music .sidebar [data-action="music:go"]';

function clear() {
  marked?.classList.remove('drop-target', 'drop-before', 'drop-after');
  marked = null;
  $$('.music .drop-line').forEach((node) => node.remove());
}
function mark(node, name) {
  if (marked === node && node.classList.contains(name)) return;
  clear();
  marked = node;
  node.classList.add(name);
}

/** A line between two rows of the open playlist. */
function drawLine(at) {
  clear();
  const list = $('.music .song-list');
  if (!list) return;
  const sheet = document.createElement('i');
  sheet.className = 'drop-line';
  sheet.dataset.extra = 'line';
  sheet.style.top = `${at * HEIGHT - 1}px`;
  list.append(sheet);
}

/**
 * Where songs would go from here: { place, at } for a playlist, { queue } for what plays next, or
 * null. `inside` says that the songs come from the open playlist.
 */
function goalAt(event, inside) {
  const under = document.elementFromPoint(event.clientX, event.clientY);
  if (!under?.closest('.music')) return null;
  const link = under.closest(LINKS);
  if (link && app.canTake(link.dataset.value)) return { place: link.dataset.value, node: link };
  if (under.closest('.up-next')) return { queue: true, node: under.closest('.up-next') };
  const body = under.closest('.body');
  if (!body || !app.canTake(app.placeNow())) return null;
  if (!app.canReorder()) return inside ? null : { place: app.placeNow(), node: body };
  const row = $('.song-list', body) && rowAt(event);
  // An empty playlist has no rows yet.
  if (!row) return inside ? null : { place: app.placeNow(), at: 0, node: body };
  return { place: app.placeNow(), at: row.at + (row.isAfter ? 1 : 0), isLine: true };
}

function show(goal) {
  if (!goal) return clear();
  if (goal.isLine) drawLine(goal.at);
  else mark(goal.node, 'drop-target');
}

/** Follows the pointer until it is let go. Returns nothing: `drop` hears where that was. */
function drag(event, { begin, move, drop }) {
  let isOn = false;
  const onMove = (e) => {
    if (!isOn) {
      if (Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 6) return;
      isOn = true;
      begin();
    }
    move(e);
  };
  const end = (e) => {
    removeEventListener('pointermove', onMove);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    removeEventListener('keydown', onKey, true);
    if (!isOn) return;
    if (e.type === 'pointerup') swallowClick();
    drop(e.type === 'pointerup' ? e : null);
    clear();
  };
  const onKey = (e) => {
    if (e.key !== 'Escape' || !isOn) return;
    e.preventDefault();
    e.stopPropagation();
    end(e);
  };
  addEventListener('pointermove', onMove);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
  addEventListener('keydown', onKey, true);
}

function dragSongs(event, at) {
  const ghost = $('#file-ghost');
  let some = [];
  drag(event, {
    begin() {
      some = app.together(at);
      ghost.className = 'song-ghost';
      ghost.innerHTML = `<span>${symbol('note', 2)}${esc(some.length === 1 ? app.name(some[0]) : `${some.length} songs`)}</span>`;
      ghost.hidden = false;
    },
    move(e) {
      ghost.style.translate = `${e.clientX + 10}px ${e.clientY + 6}px`;
      show(goalAt(e, app.canReorder()));
    },
    drop(e) {
      ghost.hidden = true;
      ghost.className = ghost.innerHTML = '';
      const goal = e && goalAt(e, app.canReorder());
      if (!goal) return;
      if (goal.queue) app.queue(some);
      else if (goal.isLine) app.reorder(some, goal.at);
      else if (goal.place !== app.placeNow()) app.addRows(some, goal.place);
    },
  });
}

/** Another order of what plays next. */
function dragNext(event, node) {
  const rows = () => $$('.music .up-next [data-queue]');
  let goal = null;
  drag(event, {
    begin: () => node.classList.add('carried'),
    move({ clientY }) {
      const all = rows();
      // What plays now stays where it is.
      const [, ...others] = all;
      const near = others.find((one) => clientY < one.getBoundingClientRect().bottom);
      const last = near ?? others.at(-1);
      // The list can end while somebody drags.
      if (!last) return;
      const { top, height } = last.getBoundingClientRect();
      const isAfter = clientY > top + height / 2;
      goal = Number(last.dataset.queue) + (isAfter ? 1 : 0);
      mark(last, isAfter ? 'drop-after' : 'drop-before');
    },
    drop(e) {
      node.classList.remove('carried');
      const from = Number(node.dataset.queue);
      const to = goal > from ? goal - 1 : goal;
      if (e && goal !== null && to !== from) app.moveInQueue(from, to);
    },
  });
}

/**
 * `hooks` is what the app can do: pick, play, together, name, canReorder, canTake, placeNow, reorder,
 * addRows, addFiles, queue and moveInQueue.
 */
export function initMusicDrag(hooks) {
  app = hooks;
  document.addEventListener('pointerdown', (event) => {
    if (event.button !== 0 || event.target.closest('input')) return;
    const next = event.target.closest('.music .up-next [data-queue]:not(.playing)');
    if (next && event.pointerType !== 'touch') return dragNext(event, next);
    const row = event.target.closest('.music .song');
    if (!row || event.target.closest('button') || event.pointerType === 'touch') return;
    dragSongs(event, Number(row.dataset.row));
  });
  document.addEventListener('click', (event) => {
    const row = event.target.closest('.music .song');
    if (!row || event.target.closest('button')) return;
    // A finger has no double click.
    if (event.pointerType === 'touch') return app.play(Number(row.dataset.row));
    app.pick(Number(row.dataset.row), {
      isRange: event.shiftKey,
      isMore: event.ctrlKey || event.metaKey,
    });
  });
  document.addEventListener('dblclick', (event) => {
    const row = event.target.closest('.music .song');
    if (row && !event.target.closest('button')) app.play(Number(row.dataset.row));
  });
  // The browser would drag the text itself.
  document.addEventListener('dragstart', (event) => {
    if (event.target.closest?.('.music')) event.preventDefault();
  });
  takers.push({
    look(event, items) {
      const fits = items.some(({ kind }) => kind === 'audio' || kind === 'folder');
      const goal = fits ? goalAt(event, false) : null;
      if (goal && !goal.queue) show(goal);
      return goal && !goal.queue ? goal : null;
    },
    leave: clear,
    take(goal, items) {
      const paths = (wanted) => items.filter(({ kind }) => kind === wanted).map(({ path }) => path);
      app.addFiles(paths('audio'), paths('folder'), goal.place, goal.at);
    },
  });
}
