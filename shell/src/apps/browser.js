import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { addressOf, findPage, samplePages } from '../data/sample-pages.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item, line } from '../shell/menu.js';
import { newTab, tabList, useTabs } from '../shell/tabs.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { toolGroup } from './ui.js';

/** `page` is "start", the id of a sample page, or "no:" and an address that cannot open. */
const fresh = () => ({ page: 'start', back: [], forward: [] });
const state = fresh();
let verticalTabs = false;

const favicon = (id) =>
  samplePages[id]
    ? `<i class="favicon" style="background:${samplePages[id].color}">${samplePages[id].name[0]}</i>`
    : symbol(id === 'start' ? 'star' : 'web');
const titleOf = ({ page }) =>
  samplePages[page]?.title ?? (page === 'start' ? 'Start Page' : page.slice(3));
const textOf = ({ page }) =>
  page === 'start' ? '' : samplePages[page] ? addressOf(page) : page.slice(3);

/* ---------- Pages ---------- */

const startPage = () =>
  `<div class="start-page"><h2>Favorites</h2><div class="favorites">${Object.entries(samplePages)
    .map(
      ([id, { name, color }]) =>
        `<button ${on('browser:go', id)}><i style="background:${color}">${name[0]}</i><span>${name}</span></button>`,
    )
    .join(
      '',
    )}</div><h2>Privacy Report</h2><div class="card privacy">${symbol('lock', 2)}<p>Known trackers will be blocked by default. This page shows no real browsing data.</p></div></div>`;

function samplePage(id) {
  const { name, color, title, text } = samplePages[id];
  const links = Object.entries(samplePages)
    .filter(([other]) => other !== id)
    .slice(0, 4)
    .map(([other, page]) => `<button ${on('browser:go', other)}>${page.name}</button>`)
    .join('');
  return `<article class="web-page" style="--color:${color}"><header><b>${name}</b><nav>${links}</nav></header><h1>${title}</h1>${text.map((part) => `<p>${part}</p>`).join('')}<p class="demo-note">This is a sample page. Web pages do not load in this prototype.</p></article>`;
}

const missingPage = (address) =>
  `<div class="web-missing"><h1>This page cannot be opened</h1><p>Web pages do not load in this prototype, so “${esc(address)}” was not contacted.</p></div>`;

const bodyOf = ({ page }) =>
  page === 'start'
    ? startPage()
    : samplePages[page]
      ? samplePage(page)
      : missingPage(page.slice(3));

const tabRow = (tab) =>
  `<div class="tab-row" data-key="row-${tab.id}"><button ${on('tabs:pick', `browser=${tab.id}`)} ${tab.selected ? 'aria-current="page"' : ''}>${tab.icon}<span>${esc(tab.name)}</span></button><button class="tab-close" ${on('tabs:close', `browser=${tab.id}`)} aria-label="Close ${esc(tab.name)}">${symbol('close', 2.6)}</button></div>`;

const render = () => ({
  className: 'browser',
  title: esc(titleOf(state)),
  page: state.page,
  sidebarHasTabs: verticalTabs,
  leading:
    toolGroup([
      {
        action: 'browser:tabs',
        label: 'Vertical tabs',
        icon: 'sidebar',
        pressed: verticalTabs,
      },
    ]) +
    toolGroup([
      {
        action: 'browser:back',
        label: 'Back',
        icon: 'back',
        way: 'back',
        disabled: !state.back.length,
      },
      {
        action: 'browser:forward',
        label: 'Forward',
        icon: 'forward',
        way: 'forward',
        disabled: !state.forward.length,
      },
    ]),
  heading: `<form class="address" data-form="address">${symbol('search', 2)}<input value="${esc(textOf(state))}" placeholder="Search or enter website name" aria-label="Address" autocomplete="off" spellcheck="false"></form>`,
  tools: toolGroup([
    { action: 'tabs:new', value: 'browser', label: 'New tab', icon: 'plus' },
    { action: 'tabs:overview', value: 'browser', label: 'Show all tabs', icon: 'copy' },
  ]),
  sidebar: verticalTabs
    ? `<nav><h3>${tabList('browser').length} Tabs</h3>${tabList('browser').map(tabRow).join('')}</nav>`
    : undefined,
  body: bodyOf(state),
});

/* ---------- Moving around ---------- */

function goTo(page) {
  if (page !== state.page) {
    state.back.push(state.page);
    state.forward = [];
    state.page = page;
  }
  openWindow('browser');
  renderWindow('browser');
}

function step(from, to) {
  if (!from.length) return;
  to.push(state.page);
  state.page = from.pop();
  renderWindow('browser');
}

function focusAddress() {
  const input = $('[data-form="address"] input');
  input?.focus();
  input?.select();
}

const submit = (form) => {
  const text = $('input', form).value.trim();
  if (!text) return;
  document.activeElement.blur();
  goTo(findPage(text) ?? `no:${text}`);
};

const pageItems = () =>
  Object.entries(samplePages)
    .map(([id, { name }]) => item(name, 'browser:go', id))
    .join('');

const menus = () => ({
  File:
    item('New Tab', 'tabs:new', 'browser', { keys: '⌘T' }) +
    item('Open Location…', 'browser:address', '', { keys: '⌘L' }),
  View:
    item(`${verticalTabs ? 'Hide' : 'Show'} Vertical Tabs`, 'browser:tabs', '', { keys: '⇧⌘L' }) +
    item('Reload Page', 'browser:reload', '', { keys: '⌘R' }),
  afterView: {
    History:
      item('Back', 'browser:back', '', { keys: '⌘[', disabled: !state.back.length }) +
      item('Forward', 'browser:forward', '', { keys: '⌘]', disabled: !state.forward.length }) +
      item('Home', 'browser:go', 'start', { keys: '⇧⌘H' }),
    Bookmarks: pageItems(),
  },
});

export const browser = {
  render,
  menus,
  submit,
  init() {
    useTabs('browser', {
      state,
      fresh,
      title: titleOf,
      icon: ({ page }) => favicon(page),
      ready: (isNew) => isNew && focusAddress(),
    });
    registerActions({
      'browser:tabs': () => {
        verticalTabs = !verticalTabs;
        renderWindow('browser');
      },
      'browser:go': goTo,
      'browser:open-tab': (page) => newTab('browser', { page }),
      'browser:back': () => step(state.back, state.forward),
      'browser:forward': () => step(state.forward, state.back),
      'browser:reload': () => renderWindow('browser'),
      'browser:address': focusAddress,
    });
    addContextMenu('[data-window="browser"] [data-action="browser:go"]', (element) => {
      const { value } = element.dataset;
      return item('Open', 'browser:go', value) + item('Open in New Tab', 'browser:open-tab', value);
    });
    addContextMenu(
      '.tab',
      (element) =>
        item('New Tab', 'tabs:new', element.dataset.value.split('=')[0]) +
        line +
        item('Close Tab', 'tabs:close', element.dataset.value),
    );
    // A press selects the whole address, ready to be typed over.
    document.addEventListener('focusin', ({ target }) => {
      if (target.closest('.address')) requestAnimationFrame(() => target.select());
    });
  },
};
