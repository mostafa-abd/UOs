/** Dictionary: what words mean, and short texts in other languages. Both come from the internet. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import {
  isRightToLeft,
  languageName,
  languages,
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
  /** null while the answer is on its way. */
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

const offline = 'Words and translations only work in the installed system.';

/* ---------- Words ---------- */

async function open(word) {
  const wanted = word.trim();
  if (!wanted) return;
  Object.assign(state, { tab: 'words', word: wanted, meanings: null, problem: '' });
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
  if (meanings.length) {
    const others = prefs.dictionaryRecent.filter((one) => one !== wanted);
    setPref('dictionaryRecent', [wanted, ...others].slice(0, KEPT));
  }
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

function wordPage() {
  const { word, meanings, problem } = state;
  if (!word)
    return '<div class="word-none"><p>Type a word on the left. The meanings are in English, also for words of other languages.</p></div>';
  const head = `<h1 dir="auto">${esc(word)}</h1>`;
  if (problem)
    return `${head}<p class="empty">${esc(problem)}</p><p class="empty"><button class="text-button" ${on('dictionary:open', word)}>Try Again</button></p>`;
  if (!meanings) return `${head}<p class="empty">Looking…</p>`;
  if (!meanings.length) return `${head}<p class="empty">Wiktionary has no page for this word.</p>`;
  const meaning = ({ text, examples }) =>
    `<li dir="auto">${esc(text)}${examples.map((one) => `<q dir="auto">${esc(one)}</q>`).join('')}</li>`;
  const part = ({ kind, meanings: list }) =>
    `<h3>${esc(kind)}</h3><ol>${list.map(meaning).join('')}</ol>`;
  const page = `https://en.wiktionary.org/wiki/${encodeURIComponent(word.replaceAll(' ', '_'))}`;
  return `<article class="word">${head}${meanings
    .map(({ language, parts }) => `<h2>${esc(language)}</h2>${parts.map(part).join('')}`)
    .join(
      '',
    )}<p class="word-from">From Wiktionary, written by volunteers, CC BY-SA 4.0. <a href="${esc(page)}" ${on('mail:go', page)}>Whole page</a></p></article>`;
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
  return `<div class="translate-pair"><div class="translate-side"><header>${chooser(0, from, 'Language of the text')}</header><textarea id="translate-text" aria-label="Text" placeholder="Type or paste a text" maxlength="${MOST_LETTERS}" dir="auto"></textarea><footer><small id="translate-count"></small><span class="grow"></span><button class="text-button primary" ${on('dictionary:translate')} ${busy ? 'disabled' : ''}>Translate</button></footer></div><button class="translate-swap" ${on('dictionary:swap')} aria-label="Swap the languages" title="Swap the languages">${symbol('swap', 2)}</button><div class="translate-side"><header>${chooser(1, to, 'Language of the translation')}</header><div class="translate-answer" data-scroll="translate">${result}</div><footer><span class="grow"></span><button class="text-button" ${on('dictionary:copy')} ${answer && !failed ? '' : 'disabled'}>Copy</button></footer></div></div><p class="translate-note">A machine at MyMemory translates, and it makes mistakes. The text is sent there when you press Translate, so do not use it for secrets. It is free for about 5,000 letters a day.</p>`;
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
