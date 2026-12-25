import { registerActions, runAction } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { timings } from '../core/motion.js';
import { reducedMotion } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { addTab, moveItem, removeTab } from '../core/tab-list.js';
import {
  closeWindow,
  getActive,
  onWindowsChange,
  openWindow,
  renderWindow,
  showWindow,
  windows,
  windowsOf,
} from './windows.js';

/**
 * Tabs inside a window. An app keeps what a page needs in one `state` object. The tab in
 * front uses that object itself, and every other tab holds a copy that waits its turn. An app with
 * several windows has tabs and such an object for each of them, by the id of the window.
 */
const groups = new Map();
const CLOSING = 190;
let nextId = 1;

/**
 * `fresh()` returns the state of a new tab and `title(state)` its name. `icon(state)` and
 * `ready(isNew)`, which runs after another tab came to the front, may be left out. So may
 * `holds(state, id)`, which returns true to keep a tab open for now.
 */
export function useTabs(app, { state, fresh, title, icon, ready, holds }) {
  const first = { id: nextId++ };
  groups.set(app, {
    app,
    state,
    fresh,
    title,
    icon,
    ready,
    holds,
    tabs: [first],
    current: first.id,
    showsBar: false,
    overview: false,
  });
}

/** For a window that is gone and does not come back. */
export const dropTabs = (window) => groups.delete(window);

const living = (group) => group.tabs.filter((tab) => !tab.leaving);
const stateOf = (group, tab) => (tab.id === group.current ? group.state : tab.saved);
const bodyOf = (app) => $(`[data-window="${app}"] > .pane > .body`);
const tabNode = (app, id) => $(`[data-window="${app}"] .tab[data-key="tab-${id}"]`);

export const hasTabs = (app) => groups.has(app);
export const tabCount = (app) => (groups.has(app) ? living(groups.get(app)).length : 0);
export const tabBarShows = (app) => Boolean(groups.get(app)?.showsBar);

/** What a sidebar needs to list the tabs. */
export const tabList = (app) => {
  const group = groups.get(app);
  return living(group).map((tab) => ({
    id: tab.id,
    name: group.title(stateOf(group, tab)),
    icon: group.icon?.(stateOf(group, tab)) ?? '',
    selected: tab.id === group.current,
  }));
};

/** The state of every tab: { id, state }. */
export const tabStates = (app) => {
  const group = groups.get(app);
  return living(group).map((tab) => ({ id: tab.id, state: stateOf(group, tab) }));
};

/* ---------- Drawing ---------- */

function strip(group) {
  const { app, tabs, current, showsBar } = group;
  const alone = living(group).length < 2 && !showsBar;
  if (alone && tabs.length < 2) return '';
  const tab = (one) => {
    const name = esc(group.title(stateOf(group, one)));
    const selected = one.id === current;
    const icon = group.icon?.(stateOf(group, one)) ?? '';
    return `<div class="tab ${one.leaving ? 'leaving' : ''} ${one.isNew ? 'new' : ''}" role="tab" data-key="tab-${one.id}" aria-selected="${selected}" title="${name}" ${on('tabs:pick', `${app}=${one.id}`)}>${selected ? '<i class="pill"></i>' : ''}<button class="tab-close" ${on('tabs:close', `${app}=${one.id}`)} aria-label="Close ${name}">${symbol('close', 2.6)}</button><span>${icon}<b>${name}</b></span></div>`;
  };
  return `<div class="tab-strip ${alone ? 'leaving' : ''}"><div class="tabs" role="tablist">${tabs.map(tab).join('')}</div><button class="add-tab" ${on('tabs:new', app)} aria-label="New tab" title="New tab">${symbol('plus', 1.9)}</button></div>`;
}

/** Draws one tab's page while another one is in front. */
function pageOf(group, tab, render) {
  const live = { ...group.state };
  Object.assign(group.state, stateOf(group, tab));
  const { body } = render();
  Object.assign(group.state, live);
  // The copy must not answer for the page itself. Drawn icons need their ids.
  return body.replace(/ (id="(?!art)|for="|data-ref="|data-form=")[^"]*"/g, '');
}

const overview = (group, render) =>
  `<div class="tab-grid">${living(group)
    .map((tab) => {
      const name = esc(group.title(stateOf(group, tab)));
      return `<div class="tab-card" data-key="card-${tab.id}" aria-current="${tab.id === group.current}"><header><button ${on('tabs:close', `${group.app}=${tab.id}`)} aria-label="Close ${name}">${symbol('close', 2.2)}</button><b>${name}</b></header><div class="shot" role="button" tabindex="0" ${on('tabs:pick', `${group.app}=${tab.id}`)} aria-label="${name}"><div inert>${pageOf(group, tab, render)}</div></div></div>`;
    })
    .join(
      '',
    )}<button class="tab-card add" data-key="card-new" ${on('tabs:new', group.app)} aria-label="New tab">${symbol('plus', 1.5)}</button></div>`;

/** Adds the tab strip, or the overview of all tabs, to what the app draws. */
export function withTabs(app, render) {
  const group = groups.get(app);
  const view = render();
  const tab = living(group).find((one) => one.id === group.current);
  const page = view.page ?? view.title;
  if (group.overview)
    return { ...view, page: 'overview', tab: 'overview', body: overview(group, render) };
  return {
    ...view,
    page: `${page}`,
    tab: group.current,
    scroll: tab.scroll,
    strip: view.sidebarHasTabs ? '' : strip(group),
  };
}

/* ---------- Changing tabs ---------- */

function park(group) {
  const tab = group.tabs.find((one) => one.id === group.current);
  if (!tab) return;
  tab.saved = { ...group.state };
  if (!group.overview) tab.scroll = bodyOf(group.app)?.scrollTop ?? 0;
}

const pillBox = (group) => {
  const node = tabNode(group.app, group.current);
  return node ? { left: node.offsetLeft, width: node.offsetWidth } : null;
};

/** The light capsule slides from the last tab to the new one. */
function slidePill(group, from) {
  const node = tabNode(group.app, group.current);
  const pill = node && $('.pill', node);
  if (!pill || !from || reducedMotion() || node.matches('.new')) return;
  const move = from.left - node.offsetLeft;
  if (!move) return;
  pill.animate(
    [
      { transform: `translateX(${move}px)`, width: `${from.width - 4}px` },
      { transform: 'none', width: `${node.offsetWidth - 4}px` },
    ],
    timings.glide,
  );
}

function bringForward(group, tab, isNew = false) {
  const from = pillBox(group);
  if (tab.id !== group.current) {
    park(group);
    group.current = tab.id;
    Object.assign(group.state, tab.saved);
  }
  group.overview = false;
  renderWindow(group.app);
  slidePill(group, from);
  group.ready?.(isNew);
}

/** For an app it opens in the window that was used last. */
export function newTab(where, values = {}) {
  const app = windowsOf(where)[0] ?? where;
  const group = groups.get(app);
  if (!group) return;
  if (!windows.has(app)) {
    openWindow(app);
    Object.assign(group.state, group.fresh(), values);
    renderWindow(app);
    return group.ready?.(true);
  }
  showWindow(app);
  const tab = { id: nextId++, saved: { ...group.fresh(), ...values }, isNew: !group.overview };
  group.tabs = addTab(group.tabs, group.current, tab);
  bringForward(group, tab, true);
  delete tab.isNew;
}

export function pickTab(app, id) {
  const group = groups.get(app);
  const tab = living(group).find((one) => one.id === id);
  if (!tab || (id === group.current && !group.overview)) return;
  bringForward(group, tab);
}

/** Closes one tab. The last one closes its window. */
export function closeTab(app, id = groups.get(app)?.current) {
  const group = groups.get(app);
  if (!group || living(group).length < 2) return closeWindow(app);
  const tab = living(group).find((one) => one.id === id);
  if (!tab || group.holds?.(stateOf(group, tab), id)) return;
  const { next } = removeTab(living(group), id);
  const wasOverview = group.overview;
  if (id === group.current) {
    bringForward(group, next);
    group.overview = wasOverview;
  }
  tab.leaving = true;
  const finish = () => {
    group.tabs = group.tabs.filter((one) => one !== tab);
    renderWindow(app);
  };
  if (reducedMotion() || wasOverview) return finish();
  renderWindow(app);
  setTimeout(finish, CLOSING);
}

export function stepTab(app, step) {
  const group = groups.get(app);
  if (!group) return;
  const tabs = living(group);
  const at = tabs.findIndex((tab) => tab.id === group.current);
  pickTab(app, tabs.at((at + step) % tabs.length).id);
}

/** ⌘1 to ⌘8 pick a tab by its place, and ⌘9 picks the last one. */
export function pickTabAt(app, place) {
  const tabs = living(groups.get(app));
  const tab = place === 9 ? tabs.at(-1) : tabs[place - 1];
  if (tab) pickTab(app, tab.id);
}

function toggleOverview(app) {
  const group = groups.get(app);
  if (!group || !windows.has(app)) return;
  if (!group.overview) park(group);
  group.overview = !group.overview;
  renderWindow(app);
}

/** A closed window comes back with one tab. */
function forgetClosed() {
  for (const group of groups.values()) {
    if (windows.has(group.app) || (group.tabs.length < 2 && !group.overview)) continue;
    group.tabs = group.tabs.filter((tab) => tab.id === group.current);
    group.overview = false;
  }
}

/* ---------- Dragging ---------- */

/** Tabs change places while one of them follows the pointer. */
function startDrag(event) {
  const node = event.target.closest('.tab');
  if (!node || event.button || event.target.closest('.tab-close')) return;
  const [app, id] = node.dataset.value.split('=');
  const group = groups.get(app);
  pickTab(app, Number(id));
  const nodes = $$('.tab', node.parentElement);
  const from = nodes.indexOf(node);
  const { offsetWidth: width, offsetLeft: left } = node;
  let to = from;
  let moved = false;

  const move = (e) => {
    const dx = e.clientX - event.clientX;
    if (!moved && Math.abs(dx) < 5) return;
    moved = true;
    const most = node.parentElement.offsetWidth - width - left;
    const shift = Math.max(-left, Math.min(most, dx));
    node.classList.add('held');
    node.style.translate = `${shift}px`;
    to = Math.max(0, Math.min(nodes.length - 1, Math.round((left + shift) / width)));
    nodes.forEach((other, i) => {
      if (other === node) return;
      const side = i > from && i <= to ? -1 : i < from && i >= to ? 1 : 0;
      other.style.translate = side ? `${side * width}px` : '';
    });
  };
  const end = () => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    if (!moved) return;
    const dropped = node.getBoundingClientRect().left;
    node.classList.remove('held');
    nodes.forEach((other) => {
      other.style.transition = 'none';
      other.style.translate = '';
      requestAnimationFrame(() => (other.style.transition = ''));
    });
    group.tabs = moveItem(group.tabs, from, to);
    renderWindow(app);
    const rest = dropped - node.getBoundingClientRect().left;
    if (!reducedMotion())
      node.animate([{ translate: `${rest}px` }, { translate: '0' }], timings.glide);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

export function initTabs() {
  const parse = (value) => {
    const [app, id] = value.split('=');
    return [app, Number(id)];
  };
  document.addEventListener('pointerdown', startDrag);
  onWindowsChange(forgetClosed);
  registerActions({
    'tabs:new': (app) => newTab(app || getActive()),
    'tabs:pick': (value) => pickTab(...parse(value)),
    'tabs:close': (value) => closeTab(...parse(value)),
    'tabs:close-front': (app) => app && closeTab(app),
    'tabs:step': (step) => stepTab(getActive(), Number(step)),
    'tabs:at': (place) => pickTabAt(getActive(), Number(place)),
    'tabs:overview': (app) => toggleOverview(app || getActive()),
    'tabs:bar': (app) => {
      const group = groups.get(app);
      group.showsBar = !group.showsBar;
      renderWindow(app);
    },
  });
  // The middle button closes a tab, as in every browser.
  document.addEventListener('auxclick', (event) => {
    const node = event.button === 1 && event.target.closest('.tab');
    if (node) runAction('tabs:close', node.dataset.value);
  });
}
