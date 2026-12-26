/** Tips: "What do you want to do?", with the way here beside the way of Windows and of a Mac. */
import { hasAction, registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { t } from '../core/language.js';
import { prefs, setPref } from '../core/prefs.js';
import { mainKeys, partsOf } from '../core/shortcuts.js';
import { symbol } from '../art/icons.js';
import { allTips, findTips, isThere, partsOfTip, tipGroups } from '../data/tips.js';
import { item, line } from '../shell/menu.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { navItem, segmented, sidebarNav } from './ui.js';

const APP = 'tips';
const state = { group: 'start', query: '', open: '' };
const from = { '': 'Both', windows: 'Windows', mac: 'Mac' };

const draw = () => renderWindow(APP);
const tipsNow = () => allTips.filter((tip) => isThere(tip, hasAction));

/** What is printed on the keys of a PC, for those who never saw the signs of a Mac. */
const PRINTED = {
  ...{ '⌘': 'Windows', '⌥': 'Alt', '⌃': 'Ctrl', '⇧': 'Shift' },
  ...{ '⎋': 'Esc', '⇥': 'Tab', '⌫': 'Backspace', '↩': 'Enter' },
};
const cap = (key) => `<kbd>${esc(prefs.tipsFrom === 'mac' ? key : (PRINTED[key] ?? key))}</kbd>`;
/** People with a PC say "Windows Shift 3", and those with a Mac ⇧⌘3. */
const placeOf = (key) => ('⌘⌃⌥⇧'.includes(key) ? '⌘⌃⌥⇧'.indexOf(key) : 4);
const inOrder = (parts) =>
  prefs.tipsFrom === 'mac' ? parts : [...parts].sort((a, b) => placeOf(a) - placeOf(b));
const caps = (parts) => `<span class="keycaps">${inOrder(parts).map(cap).join('')}</span>`;

function drawnKeys(sign) {
  if (!sign.startsWith('key:')) return caps([sign]);
  const [keys] = mainKeys(sign.slice(4));
  // Somebody has turned this shortcut off.
  return keys ? caps(partsOf(keys)) : t('its shortcut');
}

/** Keys cut the sentence into pieces, so it is translated as a whole before. */
const textOf = (tip) =>
  partsOfTip(t(tip.how))
    .map((part, i) => (i % 2 ? drawnKeys(part) : esc(part)))
    .join('');

const there = (id, name, text) =>
  !prefs.tipsFrom || prefs.tipsFrom === id
    ? `<div><dt>${name}</dt><dd>${esc(text)}</dd></div>`
    : '';

function tipRow(tip) {
  const isOpen = state.open === tip.id;
  const [label, action, value] = tip.go;
  const more = isOpen
    ? `<div class="tip-more"><p>${textOf(tip)}</p><dl>${there('windows', 'On Windows', tip.windows)}${there('mac', 'On a Mac', tip.mac)}</dl><button class="text-button primary" ${on(action, value)}>${label}</button></div>`
    : '';
  return `<article class="tip" data-key="${tip.id}"><button ${on('tips:open', tip.id)} aria-expanded="${isOpen}">${symbol(tipGroups[tip.group][1], 2)}<b>${esc(tip.ask)}</b>${symbol('chevron', 2.4)}</button>${more}</article>`;
}

function render() {
  const tips = tipsNow();
  const isSearch = Boolean(state.query.trim());
  const list = isSearch
    ? findTips(tips, state.query)
    : tips.filter(({ group }) => group === state.group);
  const groups = Object.entries(tipGroups).map(([value, [name, icon]]) =>
    navItem({
      ...{ action: 'tips:group', value, name, icon: symbol(icon, 2) },
      selected: !isSearch && value === state.group,
    }),
  );
  return {
    className: 'tips',
    sidebar: `<div class="search-field">${symbol('search', 2)}<input type="search" id="tips-find" value="${esc(state.query)}" placeholder="Search" aria-label="Search tips" autocomplete="off" spellcheck="false"></div>${sidebarNav(groups.join(''))}`,
    title: '',
    page: `${state.group}${isSearch}`,
    body: `<header class="tips-head"><h2>What do you want to do?</h2><div><span>I previously used</span>${segmented('tips:from', Object.entries(from), prefs.tipsFrom)}</div></header><div class="tip-list">${
      list.map(tipRow).join('') ||
      `<p class="empty" data-key="none">No tip contains these words. Try one word, such as “folder” or “print”.</p>`
    }</div>`,
  };
}

export const tips = {
  render,
  menus: () => ({
    Edit: item('Find', 'tips:find', '', { keys: '⌘F', icon: 'search' }),
    View:
      Object.entries(from)
        .map(([id, name]) =>
          item(id ? `Show the ${name} Method` : 'Show Both Methods', 'tips:from', id, {
            checked: prefs.tipsFrom === id,
          }),
        )
        .join('') +
      line +
      item('Keyboard Shortcuts', 'settings:open', 'shortcuts'),
  }),
  init() {
    registerActions({
      'tips:group'(group) {
        Object.assign(state, { group, query: '', open: '' });
        draw();
      },
      'tips:open'(id) {
        state.open = state.open === id ? '' : id;
        draw();
      },
      'tips:from': (id) => setPref('tipsFrom', id),
      'tips:find': () => $('#tips-find')?.select(),
      /** Opens the app at one tip, for places that want to explain themselves. */
      'tips:show'(id) {
        const tip = tipsNow().find((one) => one.id === id);
        if (tip) Object.assign(state, { group: tip.group, query: '', open: id });
        openWindow(APP);
        draw();
      },
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'tips-find') return;
      Object.assign(state, { query: target.value, open: '' });
      draw();
    });
    document.addEventListener('keydown', ({ key, target }) => {
      if (key !== 'Enter' || target.id !== 'tips-find') return;
      const [first] = findTips(tipsNow(), state.query);
      if (first) runAction('tips:open', first.id);
    });
  },
};
