/**
 * A red line under words that are spelled wrong, in every field where people write sentences, and
 * what helps on a right click. Only the part of the text that can be seen is looked at, some time
 * after a change, and the computer is only asked about words that it has not judged before.
 */
import { registerActions, runAction } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { readWords, rightWord } from '../data/correction.js';
import { likeWord, spellLanguages, wordAt, wordsIn } from '../data/spelling.js';
import { showContextMenu } from './context-menu.js';
import { chosenLayouts } from './input.js';
import { item, line } from './menu.js';
import { takesWords } from './replace.js';

const MARK = 'spelling';
const PAUSE = 300;
/** A field with less text is copied as a whole. More of it is only copied where it can be seen. */
const SHORT = 6000;
/** A paragraph that is longer has no line ends to count from, and is left alone. */
const LONGEST_LINE = 20_000;
const MOST_MARKS = 400;
const MOST_KNOWN = 8000;
const MOST_ASKED = 500;
export const MOST_OWN = 2000;

/** Word → whether it is wrong. */
const known = new Map();
/** Until the desktop starts again. */
const ignored = new Set();
let own = new Set();
/** The field with the lines: { field, back, text, from, marks: [{ range, word, at, end }] }. */
let now = null;
let timer;
let isAsking = false;
let failure = '';
/** A word is not finished while the cursor is still at its end. */
let typedAt = null;
let isWaiting = false;

const languages = () => spellLanguages(chosenLayouts());
export const spellingProblem = () => failure;

/* ---------- What is wrong ---------- */

/** Without a computer behind the page, only the mistakes that Correction knows are found. */
const demo = {
  lists: null,
  async read() {
    const texts = ['ar', 'en'].map(async (language) => {
      const answer = await fetch(`words/${language}.txt`);
      return [language, readWords(await answer.text(), language)];
    });
    this.lists ??= Object.fromEntries(await Promise.all(texts));
  },
  right(word) {
    return rightWord(word.toLowerCase(), this.lists[/[ء-ي]/.test(word) ? 'ar' : 'en']);
  },
  async check(words) {
    await this.read();
    return words.filter((word) => this.right(word));
  },
  async suggest(word) {
    await this.read();
    return [this.right(word)].filter(Boolean);
  },
};

const isWrong = (word) =>
  known.get(word) === true && !ignored.has(word) && !own.has(word.toLowerCase());

/** Asks about the words that nobody has judged yet. Returns whether there is something new. */
async function learnAbout(words) {
  const list = [...new Set(words)].filter((word) => !known.has(word)).slice(0, MOST_ASKED);
  if (!list.length) return false;
  const asked = languages();
  const wrong = new Set(await (system ? call('spell.check', asked, list) : demo.check(list)));
  if (asked.join() !== languages().join()) return true;
  if (known.size > MOST_KNOWN) known.clear();
  for (const word of list) known.set(word, wrong.has(word));
  return true;
}

/* ---------- The text behind a field ---------- */

const LOOK =
  'font letter-spacing word-spacing line-height text-align text-indent text-transform white-space overflow-wrap word-break tab-size direction unicode-bidi padding-top padding-right padding-bottom padding-left font-feature-settings font-variation-settings hyphens line-break'.split(
    ' ',
  );

/**
 * A field cannot mark parts of its text. So the same text lies over it, which nobody sees, and
 * only its lines show. It is the last child, because then drawing the window leaves all in place.
 */
function backOf(field) {
  const back = document.createElement('div');
  back.className = 'spelling-back';
  back.dataset.extra = '';
  back.setAttribute('aria-hidden', 'true');
  // These are the words of the person, whatever the language of the desktop is.
  back.translate = false;
  back.append(document.createElement('div'));
  back.firstChild.append('');
  field.parentElement.append(back);
  return back;
}

function placeBack({ field, back }) {
  const look = getComputedStyle(field);
  const text = back.firstChild;
  for (const name of LOOK) text.style.setProperty(name, look.getPropertyValue(name));
  Object.assign(back.style, {
    left: `${field.offsetLeft + field.clientLeft}px`,
    top: `${field.offsetTop + field.clientTop}px`,
    width: `${field.clientWidth}px`,
    height: `${field.clientHeight}px`,
  });
}

/** Where the lines of the text begin in the field, without how far it is scrolled. */
const move = ({ field, back, top }) =>
  (back.firstChild.style.transform = `translate(${-field.scrollLeft}px, ${top - field.scrollTop}px)`);

/** The place in the text that is at this height of the window. */
function placeAt(field, y) {
  const { left, right } = field.getBoundingClientRect();
  for (const x of [left + field.clientWidth / 2, left + 24, right - 24]) {
    const found = document.caretPositionFromPoint?.(x, y);
    if (found?.offsetNode === field) return found.offset;
  }
  return null;
}

/** Copies the paragraphs of a long text that can be seen. Returns false when that is not possible. */
function takeSeen(one) {
  const { field, back } = one;
  const text = field.value;
  const look = getComputedStyle(field);
  const [height, padding] = [parseFloat(look.lineHeight), parseFloat(look.paddingTop)];
  const box = field.getBoundingClientRect();
  if (!(height > 0) || !field.clientHeight) return false;
  // The window can be drawn smaller or larger than it is.
  const scale = box.height / field.offsetHeight || 1;
  const first = placeAt(field, box.top + (field.clientTop + height / 2) * scale);
  if (first === null) return false;
  const last = placeAt(field, box.top + (field.clientTop + field.clientHeight - 4) * scale);
  const from = text.lastIndexOf('\n', first - 1) + 1;
  let end = text.indexOf('\n', last ?? first);
  if (end < 0) end = text.length;
  if (first - from > LONGEST_LINE || end - from > 2 * LONGEST_LINE) return false;
  one.from = from;
  setText(one, text.slice(from, end));
  // All lines are equally high. So the line with this letter tells where the copy belongs.
  const line = Math.floor((field.scrollTop + height / 2 - padding) / height);
  const range = document.createRange();
  range.setStart(one.node, first - from);
  range.collapse(true);
  const rect = range.getClientRects()[0] ?? back.firstChild.getBoundingClientRect();
  const start = back.firstChild.getBoundingClientRect().top;
  const inCopy = Math.round(((rect.top - start) / scale - padding) / height - 0.1);
  one.top = Math.max(0, line - Math.max(0, inCopy)) * height;
  return true;
}

function setText(one, text) {
  if (one.node.data !== text) one.node.data = text;
  one.text = text;
}

/** Both the text that is looked at and, for any part of it, a range for the line. */
function readField(one) {
  const { field } = one;
  if (!field.isContentEditable) {
    if (!one.back?.isConnected) {
      one.back = backOf(field);
      one.node = one.back.firstChild.firstChild;
    }
    placeBack(one);
    Object.assign(one, { from: 0, top: 0, length: field.value.length });
    if (field.value.length <= SHORT) setText(one, field.value);
    else if (!takeSeen(one)) setText(one, '');
    move(one);
    return [{ text: one.text, at: (place) => [one.node, place], from: one.from }];
  }
  return seenBlocks(field).map(readBlock);
}

const BLOCKS = 'li, h2, h3, div, p';
const hasBlocks = (node) => [...node.children].some((child) => child.matches(`${BLOCKS}, ul, ol`));

/** The paragraphs of a page that can be seen. A page may also begin with words of its own. */
function seenBlocks(sheet) {
  const blocks = [...sheet.querySelectorAll(BLOCKS)].filter((node) => !hasBlocks(node));
  if (!hasBlocks(sheet)) blocks.push(sheet);
  const seen = sheet.closest('.body, [data-scroll]')?.getBoundingClientRect();
  const [top, bottom] = [Math.max(0, seen?.top ?? 0), Math.min(innerHeight, seen?.bottom ?? 1e9)];
  return blocks.filter((node) => {
    const box = node.getBoundingClientRect();
    return box.bottom > top && box.top < bottom;
  });
}

/** A word can have a bold part, so the text of a paragraph goes over all of its nodes. */
function readBlock(block) {
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  const nodes = [];
  let text = '';
  while (walker.nextNode()) {
    const node = walker.currentNode;
    nodes.push([text.length, node]);
    text += node.parentElement.closest('a') ? ' '.repeat(node.length) : node.data;
  }
  const at = (place, isEnd) => {
    const found = nodes.findLast(([start]) => (isEnd ? start < place : start <= place));
    return [found[1], place - found[0]];
  };
  return { text: text.replaceAll('\u00a0', ' '), at };
}

/* ---------- The lines ---------- */

/** Whether the cursor still stands at the end of this word, which goes on. */
function isWritten(field, range, at, end) {
  if (typedAt === null || document.activeElement !== field) return false;
  if (!field.isContentEditable) return field.selectionStart > at && field.selectionStart <= end;
  const { focusNode, focusOffset } = getSelection();
  return focusNode === range.endContainer && range.comparePoint(focusNode, focusOffset) === 0;
}

function draw() {
  clearTimeout(timer);
  if (!now) return;
  const { field } = now;
  if (!prefs.spelling || !field.isConnected || !takesWords(field)) return leave();
  // A window on another desktop has no size. The next change of the field looks again.
  if (!field.getClientRects().length) return;
  const missing = [];
  const marks = [];
  isWaiting = false;
  for (const { text, at: nodeAt, from = 0 } of readField(now)) {
    for (const { at, end, word } of wordsIn(text)) {
      if (!known.has(word)) missing.push(word);
      if (!isWrong(word) || marks.length >= MOST_MARKS) continue;
      const range = document.createRange();
      range.setStart(...nodeAt(at));
      range.setEnd(...nodeAt(end, true));
      if (isWritten(field, range, from + at, from + end)) isWaiting = true;
      else marks.push({ range, word, at: from + at, end: from + end });
    }
  }
  now.marks = marks;
  if (marks.length) CSS.highlights.set(MARK, new Highlight(...marks.map(({ range }) => range)));
  else CSS.highlights.delete(MARK);
  if (missing.length) ask(missing);
}

async function ask(words) {
  if (isAsking) return;
  isAsking = true;
  let isNew = false;
  try {
    isNew = await learnAbout(words);
    failure = '';
  } catch ({ message }) {
    // The next change tries it again. Settings says what is wrong.
    failure = message;
  }
  isAsking = false;
  if (isNew) draw();
}

function drawSoon(pause = PAUSE) {
  clearTimeout(timer);
  timer = setTimeout(draw, pause);
}

/** Takes all lines away. */
function leave() {
  clearTimeout(timer);
  CSS.highlights.delete(MARK);
  now?.back?.remove();
  watcher.disconnect();
  now = null;
}

const watcher = new ResizeObserver(() => drawSoon(100));

function enter(field) {
  if (now?.field === field) return;
  leave();
  now = { field, marks: [] };
  watcher.observe(field);
  drawSoon();
}

const isField = (target) =>
  (target?.nodeName === 'TEXTAREA' || target?.isContentEditable) && takesWords(target);
const fieldOf = (target) =>
  target?.isContentEditable ? target.closest('[contenteditable]') : target;

/** The copy changes together with the field, so that no line stands in a wrong place meanwhile. */
function follow() {
  const { field, node, text, from, length } = now;
  if (!node || field.isContentEditable) return;
  const next = field.value.slice(from, from + text.length + field.value.length - length);
  let start = 0;
  while (start < text.length && text[start] === next[start]) start++;
  let [gone, come] = [text.length - start, next.length - start];
  while (gone > 0 && come > 0 && text[start + gone - 1] === next[start + come - 1]) {
    gone--;
    come--;
  }
  // The browser moves the lines after it along, which a new text would not do.
  node.replaceData(start, gone, next.slice(start, start + come));
  Object.assign(now, { text: next, length: field.value.length });
  move(now);
}

/* ---------- The menu ---------- */

export function addOwnWord(word) {
  const small = word.toLowerCase();
  setPref('ownWords', [...prefs.ownWords.filter((one) => one !== small), small].slice(-MOST_OWN));
}

/** What the open menu is about: { field, mark, word, list }. */
let about = null;

const markAt = (x, y) =>
  now?.marks.find(({ range }) =>
    [...range.getClientRects()].some(
      (box) => x >= box.left - 1 && x <= box.right + 1 && y >= box.top - 2 && y <= box.bottom + 3,
    ),
  );

/** One word: the marked one, or else the one under the pointer. */
function wordUnder(field, x, y) {
  const chosen = field.isContentEditable
    ? String(getSelection())
    : field.value.slice(field.selectionStart, field.selectionEnd);
  if (chosen.trim()) {
    const word = wordAt(chosen.trim(), 0);
    return word?.end === chosen.trim().length ? word.word : '';
  }
  const found = document.caretPositionFromPoint?.(x, y);
  if (!found) return '';
  const { offsetNode: node, offset } = found;
  const text = node === field ? field.value : node.nodeType === Node.TEXT_NODE ? node.data : '';
  return (text && wordAt(text ?? '', offset)?.word) || '';
}

const has = (field) =>
  field.isContentEditable
    ? !getSelection().isCollapsed
    : field.selectionStart !== field.selectionEnd;

function menu() {
  const { field, mark, word, list } = about;
  const help = !mark
    ? ''
    : (list
        ? list
            .map((text, at) => item(`<b dir="auto">${esc(text)}</b>`, 'spelling:use', at))
            .join('') || item('No suggestions', 'menu:none', '', { disabled: true })
        : item('Searching…', 'menu:none', '', { disabled: true })) +
      line +
      item('Add to Dictionary', 'spelling:add') +
      item('Ignore', 'spelling:ignore') +
      line;
  const isChosen = has(field);
  return `${help}${word ? item(`Look Up “${esc(word)}”`, 'dictionary:look', word, { icon: 'search' }) + line : ''}${item('Cut', 'edit', 'cut', { keys: '⌘X', disabled: !isChosen })}${item('Copy', 'edit', 'copy', { keys: '⌘C', disabled: !isChosen })}${item('Paste', 'edit', 'paste', { keys: '⌘V' })}${item('Select All', 'edit', 'selectAll', { keys: '⌘A' })}`;
}

async function openMenu(event) {
  if (event.defaultPrevented || (event.pointerType === 'touch' && !prefs.touchMenu)) return;
  const { target, clientX: x, clientY: y } = event;
  if (!isField(target)) return;
  const field = fieldOf(target);
  if (field.disabled || field.readOnly) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  if (document.activeElement !== field) field.focus({ preventScroll: true });
  const mark = now?.field === field ? markAt(x, y) : undefined;
  const mine = (about = { field, mark, word: mark?.word ?? wordUnder(field, x, y), list: null });
  const show = () => {
    mine.isShown = true;
    showContextMenu(x, y, menu());
  };
  if (!mark) return show();
  const quick = setTimeout(show, 120);
  try {
    const list = await (system
      ? call('spell.suggest', languages(), [mark.word])
      : demo.suggest(mark.word));
    mine.list = [...new Set(list.map((text) => likeWord(text, mark.word)))];
  } catch {
    mine.list = [];
  }
  clearTimeout(quick);
  const element = document.querySelector('#context-menu');
  const isOpen = !element.hidden && !element.dataset.leaving;
  // Somebody who went on in the meantime does not want a menu any more.
  if (about !== mine || (mine.isShown && !isOpen)) return;
  show();
}

/** Writes in the place of the word, as one step that can be undone. */
function put(text) {
  const { field, mark } = about ?? {};
  if (!field?.isConnected || !mark) return;
  field.focus({ preventScroll: true });
  if (field.isContentEditable) {
    getSelection().removeAllRanges();
    getSelection().addRange(mark.range.cloneRange());
  } else {
    if (field.value.slice(mark.at, mark.end).length !== mark.end - mark.at) return;
    field.setSelectionRange(mark.at, mark.end);
  }
  document.execCommand('insertText', false, text);
  typedAt = null;
  drawSoon(0);
}

/* ---------- Start ---------- */

function sendOwn(before) {
  if (!system) return;
  const isWord = (word) => /^\p{L}(?:[\p{L}'-]*\p{L})?$/u.test(word) && word.length <= 60;
  const gone = [...before].filter((word) => !own.has(word));
  // Other apps keep them in files of their own. When that fails, they stay as they were.
  call('spell.own', [...own].filter(isWord), gone.filter(isWord)).catch(() => {});
}

/** Dictionaries that are there for this desktop are there for other apps too. */
const follows = () => call('spell.follow', languages()).catch(() => {});

export function initSpelling() {
  // Brave has no Arabic and no way to ask it, so its own lines are off.
  document.documentElement.spellcheck = false;
  if (!globalThis.Highlight) return;
  own = new Set(prefs.ownWords);
  registerActions({
    'spelling:use': (at) => put(about.list[Number(at)]),
    'spelling:add': () => about?.word && addOwnWord(about.word),
    'spelling:ignore'() {
      if (about?.word) ignored.add(about.word);
      draw();
    },
    'dictionary:look': (word) => {
      runAction('dock:open', 'dictionary');
      // The window has to be there first.
      setTimeout(() => runAction('dictionary:here', word), 60);
    },
  });
  document.addEventListener('focusin', ({ target }) => {
    if (prefs.spelling && isField(target)) enter(fieldOf(target));
  });
  document.addEventListener('input', ({ target, inputType = '' }) => {
    if (!prefs.spelling || !isField(target)) return;
    enter(fieldOf(target));
    typedAt = inputType.startsWith('insert') && !inputType.includes('Paste') ? target : null;
    follow();
    drawSoon();
  });
  document.addEventListener(
    'scroll',
    ({ target }) => {
      if (!now) return;
      if (target === now.field && now.back) move(now);
      if (target === now.field || target.contains?.(now.field)) drawSoon(150);
    },
    { capture: true, passive: true },
  );
  document.addEventListener('selectionchange', () => isWaiting && drawSoon());
  document.addEventListener('contextmenu', openMenu, true);
  onPrefChange((key) => {
    if (key === 'spelling') {
      if (!prefs.spelling) leave();
      else if (isField(document.activeElement)) enter(fieldOf(document.activeElement));
    } else if (key === 'ownWords') {
      const before = own;
      own = new Set(prefs.ownWords);
      sendOwn(before);
      draw();
    } else if (key === 'layouts') {
      known.clear();
      drawSoon();
      if (system) follows();
    }
  });
  // Not in the way of the start. It also helps after an update and with a new dictionary.
  if (system) setTimeout(() => follows().then(() => sendOwn(own)), 40_000);
}

/** After a dictionary came. */
export function newDictionary() {
  known.clear();
  drawSoon();
  sendOwn(own);
}
