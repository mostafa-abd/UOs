/**
 * Replaces short words and puts wrong ones right while typing: here in our own apps, and by the
 * bridge in the others. One Backspace or ⌘Z right after it brings back what was written.
 */
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, onSystem, system } from '../core/system.js';
import { correctionAt, readWords } from '../data/correction.js';
import { goodRules, replacementAt } from '../data/replacements.js';
import { notify } from './notifications.js';

const TEXT = new Set(['text', 'search', '']);

/** Names of files, passwords and code are written with the spelling off, each by itself. */
const isProse = (target) => {
  const own = target.closest('[spellcheck]');
  return !own || own === document.documentElement || own.spellcheck;
};
const takesWords = (target) =>
  isProse(target) &&
  (target.isContentEditable ||
    target.tagName === 'TEXTAREA' ||
    (target.tagName === 'INPUT' && TEXT.has(target.type)));

/** What stands before the cursor of a field, or null when something is selected. */
function textBefore(target) {
  if (!target.isContentEditable) {
    const { selectionStart: at, selectionEnd: end } = target;
    return at === end ? target.value.slice(0, at) : null;
  }
  const { focusNode: node, focusOffset: at, isCollapsed } = getSelection();
  // A space at the end of a line is another letter there.
  return isCollapsed && node?.nodeType === Node.TEXT_NODE
    ? node.data.slice(0, at).replaceAll('\u00a0', ' ')
    : null;
}

let isBusy = false;
/** Whether the text changes now because a word was replaced, which is a step of its own. */
export const isReplacing = () => isBusy;

/** Writes `text` in the place of the last letters before the cursor. */
function put(target, gone, text) {
  if (target.isContentEditable) {
    const { focusNode: node, focusOffset: at } = getSelection();
    getSelection().setBaseAndExtent(node, at - gone.length, node, at);
  } else target.setSelectionRange(target.selectionStart - gone.length, target.selectionStart);
  // The own change comes through the listeners again.
  isBusy = true;
  document.execCommand('insertText', false, text);
  isBusy = false;
}

/* ---------- Words that are wrong ---------- */

const words = {};
let learned = new Set();
/** The last correction, until something else is written. */
let last = null;

const languagesNow = () => (prefs.correctWords ? prefs.correctLanguages : []);
const loadWords = (language) =>
  system
    ? call('text.words', language)
    : fetch(`words/${language}.txt`).then((answer) => answer.text());

/** Only the lists that are used are in the memory. */
async function readLists() {
  const wanted = languagesNow();
  learned = new Set(prefs.ownWords);
  for (const language of Object.keys(words)) if (!wanted.includes(language)) delete words[language];
  for (const language of wanted) {
    if (words[language]) continue;
    const text = await loadWords(language);
    if (languagesNow().includes(language)) words[language] = readWords(text, language);
  }
}

const MOST_LEARNED = 500;
function learn(word) {
  if (learned.has(word)) return;
  setPref('ownWords', [...prefs.ownWords, word].slice(-MOST_LEARNED));
}

/** Whether the correction is still right before the cursor. */
const isFresh = (target) => last?.target === target && textBefore(target)?.endsWith(last.text);

function takeBack(event) {
  const { target } = event;
  if (!isFresh(target)) return;
  const { word, gone, text } = last;
  last = null;
  event.preventDefault();
  put(target, text, gone);
  learn(word);
}

/** Puts the cursor behind the word that came back. */
let goBehind = null;

/** The field brings the word back by itself, and it stays then. */
function noteUndo({ type }) {
  if (!last) return;
  const { target, word, gone, text } = last;
  last = null;
  if (!textBefore(target)?.endsWith(text)) return;
  learn(word);
  const end = target.selectionStart - text.length + gone.length;
  // The word is selected afterwards, and the next letter would take its place.
  goBehind = () => {
    if (target.isContentEditable) getSelection().collapseToEnd();
    else target.setSelectionRange(end, end);
  };
  // Text Editor is done at the end of this event. A field tells it later, see onInput.
  addEventListener(type, goBehind, { once: true });
}

/* ---------- While typing ---------- */

const rulesNow = () => (prefs.replaceText ? goodRules(prefs.replacements) : []);

function onInput({ target, inputType }) {
  if (isBusy) return;
  last = null;
  if (inputType === 'historyUndo') goBehind?.();
  goBehind = null;
  if (inputType !== 'insertText' || !(prefs.replaceText || prefs.correctWords)) return;
  if (!takesWords(target)) return;
  const before = textBefore(target);
  if (!before) return;
  const found = replacementAt(before, rulesNow());
  if (found) return put(target, found.gone, found.text);
  const fixed = correctionAt(before, words, learned);
  if (!fixed) return;
  put(target, fixed.gone, fixed.text);
  last = { target, ...fixed };
}

function send() {
  const everywhere = prefs.replaceEverywhere;
  return call('text.replace', everywhere ? rulesNow() : [], {
    languages: everywhere ? languagesNow() : [],
    learned: prefs.ownWords,
  });
}

const setSpelling = () => (document.documentElement.spellcheck = prefs.spelling);

const CORRECTING = ['correctWords', 'correctLanguages', 'ownWords'];
const SENT = ['replaceText', 'replacements', 'replaceEverywhere', ...CORRECTING];

export function initReplace() {
  setSpelling();
  const failed = ({ message }) => notify('settings', 'Words are not corrected', message);
  if (prefs.correctWords) readLists().catch(() => {});
  onPrefChange((key) => {
    if (key === 'spelling') setSpelling();
    if (CORRECTING.includes(key)) readLists().catch(failed);
  });
  document.addEventListener('input', onInput);
  document.addEventListener('beforeinput', (event) => {
    if (!last || isBusy) return;
    if (event.inputType === 'deleteContentBackward') takeBack(event);
    else if (event.inputType === 'historyUndo') noteUndo(event);
  });
  // Text Editor has its own steps, so the field never hears of them.
  const isUndo = ({ code, ctrlKey, shiftKey }) => code === 'KeyZ' && ctrlKey && !shiftKey;
  document.addEventListener('keydown', (event) => isUndo(event) && noteUndo(event), true);
  document.addEventListener('edit', (event) => event.detail === 'undo' && noteUndo(event), true);
  if (!system) return;
  onSystem('word', learn);
  onPrefChange((key) => {
    if (SENT.includes(key))
      send().catch(({ message }) => notify('settings', 'Text replacements', message));
  });
  if (prefs.replaceEverywhere) send().catch(() => {});
}
