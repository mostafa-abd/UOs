/** Keyboard: how keys repeat, and the ways to shortcuts, input sources and single keys. */
import { inRow } from '../core/language.js';
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { hasKeyLight } from '../data/key-light.js';
import { commonLayouts, labelOf } from '../data/layouts.js';
import { findShortcut } from '../data/shortcuts.js';
import {
  chosenLayouts,
  currentLayout,
  inputFacts,
  layoutName,
  loadInput,
  onLayout,
  setLayouts,
  toggleLayout,
} from '../shell/input.js';
import { renderWindow, windows } from '../shell/windows.js';
import { initKeysPane, keysPane, legend, openKeysPane } from './keys-pane.js';
import { initRecorder, stopRecording } from './keys-recorder.js';
import { initShortcutsPane, shortcutRow, shortcutsPane } from './shortcuts-pane.js';
import { button, group, heading, intro, row, slider, toggle } from './settings-rows.js';

const draw = () => renderWindow('settings');

const way = (id, name, detail) =>
  `<button class="setting way" ${on('settings:open', id)}><span>${name}<small>${detail}</small></span>${symbol('forward', 2.2)}</button>`;

function keyboardPane() {
  const count = Object.keys(prefs.shortcuts).length;
  const own = prefs.ownShortcuts.length;
  const shortcuts = [
    count ? `${count} changed` : 'Standard keys',
    ...(own ? [`${own} of your own`] : []),
  ];
  const keys = Object.keys(prefs.keyRemap).length;
  const style = prefs.keyStyle === 'windows' ? 'Windows style' : 'Mac style';
  const words = prefs.correctWords ? 'Correction is on' : 'Correction is off';
  return (
    intro('keyboard', 'Shortcuts, languages, and what each key does.') +
    group(
      way('shortcuts', 'Shortcuts', inRow(shortcuts)),
      way('input-sources', 'Input Sources', esc(inRow(chosenLayouts().map(layoutName)))),
      way('keys', 'Keys', keys ? `${style}, ${keys} changed` : style),
      way('text', 'Text Replacements and Correction', words),
    ) +
    (hasKeyLight()
      ? heading('Light') + group(slider('keyLight', 'Light of the keyboard', 'Off', 'Bright'))
      : '') +
    heading('When a key is held') +
    group(
      slider('keyRate', 'Repeat', 'Slow', 'Fast', 5, 60),
      slider('keyDelay', 'Delay before it repeats', 'Short', 'Long', 150, 1200),
      row(
        'Try it',
        '<input class="setting-field" aria-label="Hold a key here" placeholder="Hold a key here" autocomplete="off" spellcheck="false">',
        system ? '' : 'It can be changed on Universal OS, not in a browser',
      ),
    ) +
    heading('Function of each key') +
    legend() +
    (globalThis.host && !system
      ? group(
          toggle(
            'captureKeys',
            'Use Alt Tab and the Windows key here',
            'While Universal OS is in front, these keys do not reach Windows. Alt F4 still closes it. Windows never forwards Alt Space, so search with the Windows key and Space.',
          ),
        )
      : '')
  );
}

/* ---------- Input sources ---------- */

const MOST_SHOWN = 30;
let query = '';

function chosenRow(id, at, all) {
  const label = `<span class="input-label" ${id === currentLayout() ? 'data-on' : ''}>${labelOf(id)}</span>`;
  const name = esc(layoutName(id));
  const move = (step, icon, text) =>
    `<button class="round-button" ${on('layouts:move', `${at} ${at + step}`)} title="${text}" aria-label="${text}: ${name}" ${all[at + step] ? '' : 'disabled'}>${symbol(icon, 2.2)}</button>`;
  return row(
    `<span class="own-shortcut">${label}<span>${name}</span></span>`,
    `<span class="shortcut-keys">${all.length > 1 ? move(-1, 'up', 'Move up') + move(1, 'down', 'Move down') + `<button class="round-button" ${on('layouts:toggle', id)} title="Remove" aria-label="Remove ${name}">${symbol('close', 2)}</button>` : ''}</span>`,
    id === currentLayout() && all.length > 1 ? 'Currently in use' : '',
  );
}

function found() {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const chosen = chosenLayouts();
  const all = words.length ? inputFacts().known : Object.entries(commonLayouts);
  const fits = ([id, name]) => {
    const text = `${name} ${id}`.toLowerCase();
    return !chosen.includes(id) && words.every((word) => text.includes(word));
  };
  const list = all.filter(fits);
  // The layout itself comes before its variants.
  if (words.length) list.sort(([a], [b]) => a.includes('(') - b.includes('('));
  if (!list.length) return '<p class="empty">No other keyboard with this name</p>';
  const isFull = chosen.length > 3;
  return (
    group(
      ...list
        .slice(0, MOST_SHOWN)
        .map(([id, name]) => row(esc(name), button('layouts:toggle', id, 'Add', isFull))),
    ) +
    (list.length > MOST_SHOWN
      ? `<p class="setting-note">${list.length - MOST_SHOWN} more. Type more of the name.</p>`
      : '')
  );
}

const inputSourcesPane = () =>
  intro(
    'input-sources',
    'The keyboards that you type with. Up to four can be used at the same time.',
  ) +
  group(...chosenLayouts().map(chosenRow)) +
  group(
    shortcutRow(findShortcut('input-next')),
    toggle('menuInput', 'Show in menu bar', 'Click to change to the next one'),
  ) +
  heading('Add') +
  `<label class="search-field pane-search">${symbol('search', 2)}<input id="layout-search" placeholder="Search languages and layouts" aria-label="Search languages and layouts" autocomplete="off" spellcheck="false" value="${esc(query)}"></label>` +
  `<div data-list="layouts">${found()}</div>` +
  '<p class="setting-note">Shortcuts and passwords need English letters. If no keyboard here has them, English is added.</p>';

/* ---------- All of them ---------- */

export const keyboardPanes = {
  keyboard: keyboardPane,
  shortcuts: shortcutsPane,
  'input-sources': inputSourcesPane,
  keys: keysPane,
};

export function openKeyboardPane(id) {
  stopRecording();
  if (id === 'input-sources' || id === 'keyboard') loadInput().then(draw);
  if (id === 'keys') openKeysPane();
}

export function initKeyboardPane() {
  initRecorder();
  initShortcutsPane();
  initKeysPane();
  onLayout(() => windows.has('settings') && draw());
  registerActions({
    'layouts:toggle': toggleLayout,
    'layouts:move': (value) => {
      const [from, to] = value.split(' ').map(Number);
      const next = [...chosenLayouts()];
      next.splice(to, 0, ...next.splice(from, 1));
      setLayouts(next);
    },
  });
  document.addEventListener('input', ({ target }) => {
    if (target.id !== 'layout-search') return;
    query = target.value.trim();
    $('[data-list="layouts"]').innerHTML = found();
  });
}
