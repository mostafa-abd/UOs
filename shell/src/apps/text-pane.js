/** Text & Clipboard: what was copied, signs, and short words that turn into longer ones. */
import { registerActions } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { clearCopies, copies, onClipboard } from '../data/clipboard.js';
import { goodRules } from '../data/replacements.js';
import { renderWindow } from '../shell/windows.js';
import { button, group, heading, intro, row, toggle } from './settings-rows.js';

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

const ruleRows = () => {
  rows ??= prefs.replacements.map((rule) => ({ ...rule }));
  const everywhere = toggle(
    'replaceEverywhere',
    'Also in other apps',
    'Works in apps that tell the system what is written, so not in web pages or Terminal. Passwords are never read',
  );
  const list = rows.length ? group(...rows.map(ruleRow)) : '';
  return (
    group(
      toggle('replaceText', 'Replace short words', 'When you finish them with a space or a sign'),
      ...(prefs.replaceText && system ? [everywhere] : []),
    ) +
    (prefs.replaceText
      ? `${list}<div class="setting-end">${button('text:add', '', 'Add…')}</div>`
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
  onClipboard(() => count != null && $('.settings') && openTextPane());
}
