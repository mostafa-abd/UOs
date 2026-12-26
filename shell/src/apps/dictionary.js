/**
 * Dictionary: what words mean, and short texts in other languages. The computer knows many English
 * and Arabic words by itself. Everything else comes from the internet.
 */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import {
  isRightToLeft,
  languageName,
  languages,
  lookHere,
  lookUp,
  MOST_LETTERS,
  suggest,
  translate,
} from '../data/words.js';
import { item, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { segmented, sidebarNav } from './ui.js';

const APP = 'dictionary';
const KEPT = 20;
const tabs = [
  ['words', 'Dictionary'],
  ['translate', 'Translate'],
];

const state = {
  tab: 'words',
  query: '',
  hints: [],
  word: '',
  /** What the computer knows by itself. */
  here: null,
  /** From Wiktionary: null while the answer is on its way, and "" when nobody has asked. */
  meanings: [],
  problem: '',
  text: '',
  answer: '',
  found: '',
  busy: false,
  failed: '',
};
const draw = () => renderWindow(APP);
let timer = null;

const offline = 'Words and translations are only available in the installed system.';

/* ---------- Words ---------- */

function remember(word) {
  const others = prefs.dictionaryRecent.filter((one) => one !== word);
  setPref('dictionaryRecent', [word, ...others].slice(0, KEPT));
}

/** Shows what is known without the internet. Returns the word when it is still wanted then. */
async function openHere(word) {
  const wanted = word.trim();
  if (!wanted) return null;
  Object.assign(state, { tab: 'words', word: wanted, here: null, meanings: '', problem: '' });
  draw();
  const here = await lookHere(wanted).catch(() => null);
  if (state.word !== wanted) return null;
  state.here = here;
  if (here) remember(wanted);
  draw();
  return wanted;
}

async function open(word) {
  const wanted = word.trim();
  if (!wanted) return;
  const here = openHere(wanted);
  state.meanings = null;
  draw();
  await here;
  if (state.word !== wanted) return;
  state.meanings = null;
  draw();
  let meanings = [];
  let problem = '';
  try {
    if (!system) throw new Error(offline);
    meanings = await lookUp(wanted);
    // Many people begin every word with a large letter.
    if (!meanings.length && wanted !== wanted.toLowerCase())
      meanings = await lookUp(wanted.toLowerCase());
  } catch (error) {
    problem = error instanceof SyntaxError ? 'The answer could not be read' : error.message;
  }
  if (state.word !== wanted) return;
  Object.assign(state, { meanings, problem });
  if (meanings.length) remember(wanted);
  draw();
  const body = $('.dictionary .body');
  if (body) body.scrollTop = 0;
}

async function hint() {
  const wanted = state.query.trim();
  let hints = [];
  if (wanted.length > 1 && system)
    try {
      hints = await suggest(wanted);
    } catch {
      // The word can still be looked up as it is.
    }
  if (state.query.trim() !== wanted) return;
  state.hints = hints;
  draw();
}

function wordList() {
  const isSearch = Boolean(state.query.trim());
  const list = isSearch ? state.hints : prefs.dictionaryRecent;
  const title = isSearch ? '' : list.length ? '<h3>Recent</h3>' : '';
  return `<div class="search-field">${symbol('search', 2)}<input type="search" id="dictionary-find" value="${esc(state.query)}" placeholder="Look up a word" aria-label="Look up a word" autocomplete="off" spellcheck="false" dir="auto"></div>${sidebarNav(
    `${title}${list.map((word) => `<button ${on('dictionary:open', word)} ${word === state.word ? 'aria-current="page"' : ''}><span dir="auto">${esc(word)}</span></button>`).join('')}`,
  )}`;
}

const meaning = ({ text, examples }) =>
  `<li dir="auto">${esc(text)}${examples.map((one) => `<q dir="auto">${esc(one)}</q>`).join('')}</li>`;
const part = ({ kind, meanings }) =>
  `<h3>${esc(kind)}</h3><ol>${meanings.map(meaning).join('')}</ol>`;

/** Words that lead to their own page. */
const wordsRow = (title, list) =>
  list.length
    ? `<h3>${title}</h3><p class="word-row">${list.map((one) => `<button ${on('dictionary:here', one)} dir="auto">${esc(one)}</button>`).join('')}</p>`
    : '';

function herePart({ word, parts, same, arabic, english }) {
  const form = word.toLowerCase() === state.word.toLowerCase() ? '' : `<p>From “${esc(word)}”</p>`;
  const isArabic = /[ء-ي]/.test(word);
  const sources = [
    parts.length || (same.length && !isArabic) ? 'WordNet 3.0' : '',
    arabic.length || english.length ? 'FreeDict' : '',
    same.length && isArabic ? 'Ayaspell' : '',
  ].filter(Boolean);
  return `<section>${form}${wordsRow('In Arabic', arabic)}${wordsRow('In English', english)}${parts.map(part).join('')}${wordsRow('Similar words', same)}<p class="word-from">From this computer, without the internet: ${sources.join(' · ')}</p></section>`;
}

function onlinePart() {
  const { word, here, meanings, problem } = state;
  if (problem)
    return `<p class="empty">${esc(problem)}</p><p class="empty"><button class="text-button" ${on('dictionary:open', word)}>Try Again</button></p>`;
  if (meanings === null) return '<p class="empty">Searching…</p>';
  if (meanings === '')
    return `${here ? '' : '<p class="empty">This word is not in the dictionary.</p>'}<p class="empty"><button class="text-button" ${on('dictionary:open', word)}>Ask Wiktionary</button></p>`;
  if (!meanings.length) return '<p class="empty">Wiktionary has no page for this word.</p>';
  const page = `https://en.wiktionary.org/wiki/${encodeURIComponent(word.replaceAll(' ', '_'))}`;
  return `${meanings
    .map(({ language, parts }) => `<h2>${esc(language)}</h2>${parts.map(part).join('')}`)
    .join(
      '',
    )}<p class="word-from">From Wiktionary, written by volunteers, CC BY-SA 4.0. <a href="${esc(page)}" ${on('mail:go', page)}>Whole page</a></p>`;
}

function wordPage() {
  const { word, here } = state;
  if (!word)
    return '<div class="word-none"><p>Type a word on the left. The meanings are in English, including for words of other languages.</p></div>';
  return `<article class="word"><h1 dir="auto">${esc(word)}</h1>${here ? herePart(here) : ''}${onlinePart()}</article>`;
}

/* ---------- Translations ---------- */

async function run() {
  const text = state.text.trim();
  const [from, to] = prefs.translateLanguages;
  if (!text || state.busy) return;
  Object.assign(state, { busy: true, failed: '' });
  draw();
  try {
    if (!system) throw new Error(offline);
    const { text: answer, from: found } = await translate(text, from, to);
    Object.assign(state, { answer, found });
  } catch (error) {
    state.failed = error instanceof SyntaxError ? 'The answer could not be read' : error.message;
  }
  state.busy = false;
  draw();
}

function swap() {
  const [from, to] = prefs.translateLanguages;
  const { text, answer, found } = state;
  Object.assign(state, { text: answer || text, answer: answer ? text : '', found: '' });
  setPref('translateLanguages', [to, from || found || (to === 'en' ? 'ar' : 'en')]);
  draw();
}

const chooser = (which, now, label) => {
  const list = languages
    .map((code) => [code, languageName(code)])
    .sort(([, a], [, b]) => a.localeCompare(b));
  if (which === 0)
    list.unshift(['', state.found ? `${languageName(state.found)} (detected)` : 'Detect language']);
  return `<label class="select"><select data-translate="${which}" aria-label="${label}">${list
    .map(
      ([code, name]) =>
        `<option value="${code}" ${code === now ? 'selected' : ''}>${esc(name)}</option>`,
    )
    .join('')}</select>${symbol('select', 2.2)}</label>`;
};

function translatePage() {
  const [from, to] = prefs.translateLanguages;
  const { answer, busy, failed } = state;
  const result = failed
    ? `<p class="translate-problem">${esc(failed)}</p>`
    : `<p class="${busy ? 'busy' : ''}" dir="${isRightToLeft(to) ? 'rtl' : 'ltr'}" lang="${to}">${esc(answer) || (busy ? 'Translating…' : '')}</p>`;
  return `<div class="translate-pair"><div class="translate-side"><header>${chooser(0, from, 'Language of the text')}</header><textarea id="translate-text" aria-label="Text" placeholder="Type or paste a text" maxlength="${MOST_LETTERS}" dir="auto"></textarea><footer><small id="translate-count"></small><span class="grow"></span><button class="text-button primary" ${on('dictionary:translate')} ${busy ? 'disabled' : ''}>Translate</button></footer></div><button class="translate-swap" ${on('dictionary:swap')} aria-label="Swap the languages" title="Swap the languages">${symbol('swap', 2)}</button><div class="translate-side"><header>${chooser(1, to, 'Language of the translation')}</header><div class="translate-answer" data-scroll="translate">${result}</div><footer><span class="grow"></span><button class="text-button" ${on('dictionary:copy')} ${answer && !failed ? '' : 'disabled'}>Copy</button></footer></div></div><p class="translate-note">The text is translated by MyMemory automatically and can contain mistakes. It is sent there when you press Translate, so do not use it for confidential texts. It is free for about 5,000 letters a day.</p>`;
}

const count = () => {
  const label = $('#translate-count');
  if (label) label.textContent = state.text ? `${state.text.length} / ${MOST_LETTERS}` : '';
};

export const dictionary = {
  render: () => ({
    className: `dictionary ${state.tab}`,
    heading: `<span class="grow"></span>${segmented('dictionary:tab', tabs, state.tab)}`,
    ...(state.tab === 'words' ? { sidebar: wordList() } : {}),
    page: state.tab,
    body: state.tab === 'words' ? wordPage() : translatePage(),
    ready() {
      const field = $('#translate-text');
      if (field && field.value !== state.text) field.value = state.text;
      count();
    },
  }),
  menus: () => ({
    Edit: item('Look Up a Word', 'dictionary:find', '', { keys: '⌥⌘F', icon: 'search' }),
    View:
      tabs
        .map(([id, name], i) =>
          item(name, 'dictionary:tab', id, { keys: `⌘${i + 1}`, checked: state.tab === id }),
        )
        .join('') +
      line +
      item('Swap Languages', 'dictionary:swap', '', { disabled: state.tab !== 'translate' }) +
      item('Clear Recent Words', 'dictionary:forget', '', {
        disabled: !prefs.dictionaryRecent.length,
      }),
  }),
  init() {
    registerActions({
      'dictionary:open': open,
      /** Without the internet. */
      'dictionary:here': openHere,
      'dictionary:find'() {
        state.tab = 'words';
        draw();
        $('#dictionary-find')?.focus();
        $('#dictionary-find')?.select();
      },
      'dictionary:tab'(tab) {
        state.tab = tab;
        draw();
        $(tab === 'words' ? '#dictionary-find' : '#translate-text')?.focus();
      },
      /** The text is only put there. It is sent when Translate is pressed. */
      'dictionary:put'(text) {
        const cut = text.trim().slice(0, MOST_LETTERS);
        Object.assign(state, { tab: 'translate', text: cut, answer: '', failed: '' });
        draw();
        $('#translate-text')?.focus();
      },
      'dictionary:forget': () => setPref('dictionaryRecent', []),
      'dictionary:translate': run,
      'dictionary:swap': swap,
      'dictionary:copy': () =>
        navigator.clipboard.writeText(state.answer).then(
          () => notify(APP, 'The translation was copied', state.answer),
          () => notify(APP, 'It was not copied', 'Select the text and use Copy instead.'),
        ),
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id === 'dictionary-find') {
        state.query = target.value;
        clearTimeout(timer);
        timer = setTimeout(hint, 300);
      } else if (target.id === 'translate-text') {
        state.text = target.value;
        count();
      }
    });
    document.addEventListener('change', ({ target }) => {
      const which = target.dataset?.translate;
      if (which == null) return;
      const next = [...prefs.translateLanguages];
      next[which] = target.value;
      setPref('translateLanguages', next);
      state.found = '';
      draw();
      if (Number(which) === 1 && state.answer) runAction('dictionary:translate');
    });
    document.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      if (event.target.id === 'dictionary-find') open(event.target.value);
      if (event.target.id === 'translate-text' && (event.ctrlKey || event.metaKey)) run();
    });
  },
};
