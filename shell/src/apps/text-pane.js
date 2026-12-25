/** Text & Clipboard: what was copied, signs, and short words that turn into longer ones. */
import { registerActions } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { clearCopies, copies, onClipboard } from '../data/clipboard.js';
import { goodRules } from '../data/replacements.js';
import { renderWindow } from '../shell/windows.js';
import { button, group, heading, intro, row, switchRow, toggle } from './settings-rows.js';

let count = null;
/** The rows that are being written, also those that are not complete. */
let rows = null;

const TONES = ['', '🏻', '🏼', '🏽', '🏾', '🏿'];

const historyRows = (keys) => {
  const things = count === 1 ? '1 thing' : `${count} things`;
  const text = count ? things : 'Empty';
  return group(
    toggle(
      'clipboardHistory',
      'Keep what I copy',
      'The last 25 texts, pictures and files, until you log out. Pinned ones stay',
    ),
    ...(prefs.clipboardHistory
      ? [
          row('Open it', keys + button('insert:copies', '', 'Show')),
          row(
            'Kept now',
            `<span class="value nowrap">${text}</span>${button('text:clear', '', 'Clear', !count)}`,
            'Pinned things stay. Passwords from password managers are never kept',
          ),
        ]
      : []),
  );
};

const signRows = (keys) =>
  group(
    row('Open it', keys + button('insert:emoji', '', 'Show')),
    row(
      'Skin color',
      `<div class="look-choice tone-choice">${TONES.map((tone, at) => `<button ${on('text:tone', at)} aria-pressed="${prefs.skinTone === at}" aria-label="Skin color ${at + 1}">✋${tone}</button>`).join('')}</div>`,
    ),
  );

function ruleRow({ from, to }, at) {
  const field = (key, value, hint, most) =>
    `<input class="setting-field" data-rule="${key}" value="${esc(value)}" placeholder="${hint}" maxlength="${most}" dir="auto" autocomplete="off" spellcheck="false" aria-label="${hint}">`;
  return `<div class="setting rule">${field('from', from, 'Short', 40)}${symbol('chevron', 2)}${field('to', to, 'Long', 500)}<button class="drop" ${on('text:drop', at)} aria-label="Remove">${symbol('minus', 2.4)}</button></div>`;
}

/** One switch for both, because one listener does both. */
const everywhere = () =>
  system
    ? [
        toggle(
          'replaceEverywhere',
          'Also in other apps',
          'Works in apps that tell the system what is written, so not in web pages or Terminal. Passwords are never read',
        ),
      ]
    : [];

const ruleRows = () => {
  rows ??= prefs.replacements.map((rule) => ({ ...rule }));
  const list = rows.length ? group(...rows.map(ruleRow)) : '';
  return (
    group(
      toggle('replaceText', 'Replace short words', 'When you finish them with a space or a sign'),
      ...(prefs.replaceText ? everywhere() : []),
    ) +
    (prefs.replaceText
      ? `${list}<div class="setting-end">${button('text:add', '', 'Add…')}</div>`
      : '')
  );
};

const CORRECTED = { ar: 'Arabic', en: 'English' };

const correctionRows = () => {
  const isOn = prefs.correctWords;
  const languages = Object.entries(CORRECTED).map(([id, name]) =>
    switchRow(name, prefs.correctLanguages.includes(id), on('text:language', id)),
  );
  const own = prefs.ownWords.map(
    (word, at) =>
      `<button class="own-word" ${on('text:forget', at)} title="Remove" aria-label="Remove ${esc(word)}"><span dir="auto">${esc(word)}</span>${symbol('close', 2.4)}</button>`,
  );
  const add =
    '<form class="word-form" data-form="own-word"><input class="setting-field" name="word" maxlength="40" dir="auto" autocomplete="off" spellcheck="false" placeholder="A word or a name" aria-label="A word or a name"><button class="text-button">Add</button></form>';
  return (
    group(
      toggle(
        'correctWords',
        'Put wrong words right',
        'When a word ends, and only when the mistake is clear. Backspace or ⌘Z right after it brings back what you wrote, and the word is left alone from then on',
      ),
      ...(isOn ? [...languages, ...everywhere()] : []),
    ) +
    (isOn
      ? heading('Words that stay as they are') +
        group(...(own.length ? [`<div class="setting own-words">${own.join('')}</div>`] : []), add)
      : '')
  );
};

/** `keysOf` draws the keys of a shortcut, as the other panes do. */
export const textPane = (keysOf) =>
  intro('text', 'What you copied, emoji, and words that you do not want to write out.') +
  heading('Clipboard history') +
  historyRows(keysOf('insert-copies')) +
  heading('Emoji &amp; symbols') +
  signRows(keysOf('insert-emoji')) +
  heading('Text replacements') +
  ruleRows() +
  heading('Correction') +
  correctionRows() +
  heading('Spelling') +
  group(
    toggle(
      'spelling',
      'Check spelling',
      'A red line under wrong English words in Notes, Mail and Messages',
    ),
  );

export async function openTextPane() {
  const next = (await copies().catch(() => [])).length;
  if (next === count) return;
  count = next;
  renderWindow('settings');
}

const keepRules = () => setPref('replacements', goodRules(rows));

export function initTextPane() {
  registerActions({
    'text:clear': () => clearCopies().catch(() => {}),
    'text:tone': (tone) => {
      setPref('skinTone', Number(tone));
      renderWindow('settings');
    },
    'text:add': () => {
      rows.push({ from: '', to: '' });
      renderWindow('settings');
      $$('[data-rule="from"]').at(-1)?.focus();
    },
    'text:language': (id) => {
      const now = prefs.correctLanguages;
      setPref(
        'correctLanguages',
        now.includes(id) ? now.filter((one) => one !== id) : [...now, id],
      );
      renderWindow('settings');
    },
    'text:forget': (at) => {
      setPref('ownWords', prefs.ownWords.toSpliced(Number(at), 1));
      renderWindow('settings');
    },
    'text:drop': (at) => {
      rows.splice(Number(at), 1);
      keepRules();
      renderWindow('settings');
    },
  });
  document.addEventListener('input', ({ target }) => {
    const { rule } = target.dataset ?? {};
    if (!rule) return;
    const at = $$('.setting.rule').indexOf(target.closest('.rule'));
    if (rows?.[at]) rows[at][rule] = target.value;
  });
  document.addEventListener('change', ({ target }) => {
    if (target.dataset?.rule) keepRules();
  });
  document.addEventListener('submit', (event) => {
    if (event.target.dataset.form !== 'own-word') return;
    event.preventDefault();
    const word = event.target.elements.word.value.trim();
    if (!word) return;
    // Mistakes of two words, such as "ان شاء", have one space.
    const kept = word.replace(/\s+/gu, ' ').toLowerCase();
    event.target.reset();
    setPref('ownWords', [...prefs.ownWords.filter((one) => one !== kept), kept].slice(-500));
    renderWindow('settings');
  });
  onClipboard(() => count != null && $('.settings') && openTextPane());
}
