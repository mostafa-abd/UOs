/** Finding and replacing in the Text Editor: the bar above the text, and the marks behind it. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { findAll, nextMatch, replaceAll } from '../core/text.js';
import { symbol } from '../art/icons.js';

/** More marks than this would take long to draw. The ones around the current match are shown. */
const MOST_MARKS = 1000;
const NAMES = ['editor-found', 'editor-found-now'];

const find = { open: false, replaces: false, wanted: '', by: '', matchCase: false };
let places = [];
let current = -1;
/** What was searched last: a long text is not searched twice. */
let searched = {};
/** The window: { field, text, selection, put(text, from, to), redraw } of the text in front. */
let page;
let timer;

export const findIsOpen = () => find.open;

const button = (action, label, icon, value = '') =>
  `<button type="button" ${on(action, value)} aria-label="${label}" title="${label}">${symbol(icon, 2)}</button>`;

export function findBar() {
  if (!find.open) return '';
  const second = find.replaces
    ? `<div><label class="search-field"><input id="editor-replace" value="${esc(find.by)}" placeholder="Replace with" aria-label="Replace with" dir="auto" autocomplete="off" spellcheck="false"></label><button type="button" class="text-button" ${on('editor:replace')}>Replace</button><button type="button" class="text-button" ${on('editor:replace-all')}>All</button></div>`
    : '';
  return `<div class="find-bar" data-key="find" role="search"><div><label class="search-field">${symbol('search', 2)}<input id="editor-find" value="${esc(find.wanted)}" placeholder="Find" aria-label="Find" dir="auto" autocomplete="off" spellcheck="false"><small role="status">${countText()}</small></label><button type="button" class="match-case" ${on('editor:match-case')} aria-pressed="${find.matchCase}" aria-label="Match case" title="Match case">Aa</button>${button('editor:next', 'Previous match', 'back', '-1')}${button('editor:next', 'Next match', 'forward', '1')}${button('editor:find-close', 'Close', 'close')}</div>${second}</div>`;
}

function countText() {
  if (!find.wanted) return '';
  const total = places.length / 2;
  if (!total) return 'Not found';
  return current < 0 ? `${total}` : `${current + 1} of ${total}`;
}

function search() {
  const { text } = page;
  const { wanted, matchCase } = find;
  if (searched.text === text && searched.wanted === wanted && searched.matchCase === matchCase)
    return;
  searched = { text, wanted, matchCase };
  places = findAll(text, wanted, matchCase);
}

/* ---------- Marks ---------- */

/**
 * A field cannot color parts of its text. So the same text lies behind it, without a color of its
 * own, and only its marks are seen. It is there while the bar is open.
 */
function backOf(field) {
  const back = field.parentElement.querySelector('.editor-marks') ?? newBack(field);
  // The same letters as in the text, so that every mark is in its place.
  back.style.cssText = field.style.cssText;
  Object.assign(back.style, { color: 'transparent', textDecoration: 'none' });
  return back;
}

function newBack(field) {
  const back = document.createElement('div');
  back.className = 'editor-text editor-marks';
  back.dataset.extra = '';
  // A translated copy has other letters, and the marks would be in the wrong place.
  back.translate = false;
  back.setAttribute('aria-hidden', 'true');
  field.before(back);
  return back;
}

const rangeOf = (node, i) =>
  new StaticRange({
    startContainer: node,
    startOffset: places[i * 2],
    endContainer: node,
    endOffset: places[i * 2 + 1],
  });

function drawMarks() {
  const { field, text } = page;
  if (!find.open || !globalThis.Highlight) return clearMarks();
  const back = backOf(field);
  // The last line end is only a line of its own when something follows it.
  if (back.firstChild?.data !== `${text}\n`) back.textContent = `${text}\n`;
  back.scrollTop = field.scrollTop;
  back.scrollLeft = field.scrollLeft;
  const total = places.length / 2;
  const from = Math.max(0, Math.min(total - MOST_MARKS, Math.max(0, current) - MOST_MARKS / 2));
  const all = [];
  for (let i = from; i < Math.min(total, from + MOST_MARKS); i++)
    if (i !== current) all.push(rangeOf(back.firstChild, i));
  CSS.highlights.set(NAMES[0], new Highlight(...all));
  const now = current < 0 ? [] : [rangeOf(back.firstChild, current)];
  CSS.highlights.set(NAMES[1], new Highlight(...now));
}

function clearMarks() {
  for (const name of NAMES) globalThis.CSS?.highlights?.delete(name);
  document.querySelectorAll('.editor-marks').forEach((back) => back.remove());
}

export function scrollMarks(field) {
  const back = field.parentElement.querySelector('.editor-marks');
  if (back) Object.assign(back, { scrollTop: field.scrollTop, scrollLeft: field.scrollLeft });
}

/** Brings the current match into view, when it is not there already. */
function reveal() {
  const { field } = page;
  const node = field.parentElement.querySelector('.editor-marks')?.firstChild;
  if (current < 0 || !node) return;
  const range = document.createRange();
  range.setStart(node, places[current * 2]);
  range.setEnd(node, places[current * 2 + 1]);
  const match = range.getBoundingClientRect();
  const seen = field.getBoundingClientRect();
  if (match.top < seen.top + 8 || match.bottom > seen.bottom - 8)
    field.scrollTop += (match.top + match.bottom - seen.top - seen.bottom) / 2;
  if (match.left < seen.left + 8 || match.right > seen.right - 24)
    field.scrollLeft += (match.left + match.right - seen.left - seen.right) / 2;
  scrollMarks(field);
}

/* ---------- Moving ---------- */

function drawCount() {
  const node = $('.find-bar [role="status"]');
  if (node) node.textContent = countText();
}

/** After the text or the search has changed. The current match stays where the selection is. */
export function refreshFind() {
  if (!find.open || !page?.field) return clearMarks();
  search();
  const [from, to] = page.selection;
  const at = nextMatch(places, from);
  current = places[at * 2] === from && places[at * 2 + 1] === to ? at : -1;
  drawMarks();
  drawCount();
}

/** While the user types, a long text is only searched when there is a pause. */
export function refreshFindSoon() {
  if (!find.open) return;
  clearTimeout(timer);
  timer = setTimeout(refreshFind, page.text.length > 100_000 ? 400 : 60);
}

function go(index) {
  current = index;
  if (index >= 0) page.select(places[index * 2], places[index * 2 + 1]);
  drawMarks();
  drawCount();
  reveal();
}

function step(way = 1) {
  if (!find.wanted) return open(find.replaces);
  if (!find.open) {
    find.open = true;
    page.redraw();
  }
  search();
  const [from, to] = page.selection;
  // A match that is selected already is left, in both directions.
  go(way > 0 ? nextMatch(places, to > from ? from + 1 : from) : nextMatch(places, from, -1));
}

function open(replaces) {
  const [from, to] = page.selection;
  const chosen = page.text.slice(from, Math.min(to, from + 200));
  if (chosen && !chosen.includes('\n')) find.wanted = chosen;
  Object.assign(find, { open: true, replaces });
  page.redraw();
  refreshFind();
  const field = $('#editor-find');
  field.focus();
  field.select();
}

function close() {
  if (!find.open) return;
  find.open = false;
  clearTimeout(timer);
  clearMarks();
  page.redraw();
  page.focus();
}

/** The first click selects a match, and the next one replaces it and goes on. */
function replaceOne() {
  if (!find.wanted) return;
  search();
  const [from, to] = page.selection;
  const at = nextMatch(places, from);
  if (at < 0) return drawCount();
  if (places[at * 2] !== from || places[at * 2 + 1] !== to) return go(at);
  const end = from + find.by.length;
  page.put(page.text.slice(0, from) + find.by + page.text.slice(to), end, end);
  search();
  go(nextMatch(places, end));
}

function replaceEvery() {
  if (!find.wanted) return;
  search();
  const count = places.length / 2;
  if (!count) return drawCount();
  const [from] = page.selection;
  page.put(replaceAll(page.text, places, find.by), from, from);
  refreshFind();
  const node = $('.find-bar [role="status"]');
  if (node) node.textContent = `${count} replaced`;
}

export function initEditorFind(window) {
  page = window;
  registerActions({
    'editor:find': () => open(find.open && find.replaces),
    'editor:find-replace': () => open(true),
    'editor:find-close': close,
    'editor:next': (way) => step(Number(way)),
    'editor:replace': replaceOne,
    'editor:replace-all': replaceEvery,
    'editor:match-case': () => {
      find.matchCase = !find.matchCase;
      page.redraw();
      refreshFind();
    },
  });
  document.addEventListener('input', ({ target }) => {
    if (target.id === 'editor-replace') find.by = target.value;
    if (target.id !== 'editor-find') return;
    find.wanted = target.value;
    clearTimeout(timer);
    timer = setTimeout(
      () => {
        search();
        go(nextMatch(places, page.selection[0]));
      },
      page.text.length > 100_000 ? 300 : 0,
    );
  });
  document.addEventListener('keydown', (event) => {
    if (!event.target.closest?.('.find-bar')) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'Enter' && event.target.matches('input')) {
      event.preventDefault();
      if (event.target.id === 'editor-replace') replaceOne();
      else step(event.shiftKey ? -1 : 1);
    }
  });
}
