import { registerActions, runAction } from '../core/actions.js';
import { evaluate, formatNumber } from '../core/arithmetic.js';
import { $, esc, isSmallScreen, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { iconFor, appName } from '../data/apps.js';
import { catalog, findApp, sources, storeOf } from '../data/catalog.js';
import { settingsPanes } from '../data/settings-panes.js';
import { systemApps } from '../data/system-apps.js';
import { symbol } from '../art/icons.js';
import { appOfRow } from './app-drag.js';
import { addContextMenu } from './context-menu.js';
import { appMenu } from './dock.js';
import { closeLayer, closePopovers, layerIsOpen, openLayer } from './overlays.js';

const builtIn = Object.keys(systemApps).filter((id) => id !== 'apps' && !systemApps[id].hidden);
let mode = null;
let selected = 0;
let category = 'all';

const field = (icon, placeholder, label) =>
  `<label class="search-capsule">${symbol(icon, 2)}<input id="spotlight-input" placeholder="${placeholder}" aria-label="${label}" autocomplete="off" spellcheck="false"></label>`;

function openSearch() {
  closePopovers();
  mode = 'search';
  selected = 0;
  openLayer(
    `<div class="spotlight" role="dialog" aria-label="Search" data-backdrop="true">${field('search', 'Search', 'Search')}<div class="smoke glass thick" id="results" hidden></div></div>`,
  );
  $('#spotlight-input').focus();
}

export function openLauncher() {
  closePopovers();
  if (mode === 'apps' && layerIsOpen()) return closeLayer();
  mode = 'apps';
  category = 'all';
  openLayer(
    `<div class="spotlight launcher" role="dialog" aria-label="Apps" data-backdrop="true">${field('grid', 'Applications', 'Search apps')}<div class="smoke glass thick"><div class="chips" id="chips"></div><div id="app-grid"></div></div></div>`,
  );
  renderLauncher();
  if (!isSmallScreen()) $('#spotlight-input').focus();
}

/** The name of an app, with the words that people from other systems know it by. */
const wordsOf = (id) => `${appName(id)} ${systemApps[id]?.words ?? ''}`.toLowerCase();

const tile = (id) =>
  `<button ${on('launch', id)}>${iconFor(id)}<span>${appName(id)}</span></button>`;

function renderLauncher() {
  const query = $('#spotlight-input').value.trim().toLowerCase();
  const kinds = { all: 'All', system: 'System', ...sources };
  $('#chips').innerHTML = Object.entries(kinds)
    .map(
      ([id, name]) =>
        `<button ${on('launcher:category', id)} aria-pressed="${id === category}">${name}</button>`,
    )
    .join('');
  const kindOf = (id) => (systemApps[id] ? 'system' : findApp(id).source);
  const matches = [...builtIn, ...prefs.installed]
    .filter((id) => (category === 'all' || kindOf(id) === category) && wordsOf(id).includes(query))
    .sort((a, b) => appName(a).localeCompare(appName(b)));
  // The store of each system has its own icon, also before it is set up.
  const stores = Object.entries(storeOf)
    .filter(
      ([id, { name, real }]) =>
        real &&
        !prefs.installed.includes(real) &&
        (category === 'all' || category === id) &&
        name.toLowerCase().includes(query),
    )
    .map(
      ([id, { name, real }]) =>
        `<button ${on('store:open', id)}>${iconFor(real)}<span>${name}</span></button>`,
    );
  const suggestions =
    category === 'all' && !query
      ? `<div class="apps suggested">${['settings', 'files', 'browser', 'notes', 'store', 'photos', 'calendar'].map(tile).join('')}</div><hr>`
      : '';
  $('#app-grid').innerHTML =
    matches.length || stores.length
      ? `${suggestions}<div class="apps">${[...matches.map(tile), ...stores].join('')}</div>`
      : '<p class="empty">No apps here yet. Get some from the Store.</p>';
}

function findResults(query) {
  const answer = evaluate(query);
  const results =
    answer === null
      ? []
      : [
          {
            action: 'launch',
            value: 'calculator',
            icon: 'calculator',
            title: formatNumber(answer),
            detail: `${query} =`,
          },
        ];
  for (const id of builtIn)
    results.push({
      action: 'launch',
      value: id,
      icon: id,
      title: appName(id),
      detail: 'App',
      words: wordsOf(id),
    });
  for (const app of catalog) {
    const installed = prefs.installed.includes(app.id);
    results.push({
      action: installed ? 'launch' : 'store:find',
      value: app.id,
      icon: app.id,
      title: app.name,
      detail: installed ? 'App' : `${app.about} · Store`,
    });
  }
  for (const id of prefs.installed.filter((id) => !catalog.some((app) => app.id === id)))
    results.push({ action: 'launch', value: id, icon: id, title: appName(id), detail: 'App' });
  for (const pane of settingsPanes) {
    results.push({
      action: 'settings:open',
      value: pane.id,
      icon: 'settings',
      title: pane.name,
      detail: 'System Settings',
    });
  }
  const rank = (title) => (title.toLowerCase().startsWith(query) ? 0 : 1);
  return results
    .filter((r) => r.detail.endsWith('=') || (r.words ?? r.title.toLowerCase()).includes(query))
    .sort(
      (a, b) =>
        Number(b.detail.endsWith('=')) - Number(a.detail.endsWith('=')) ||
        rank(a.title) - rank(b.title),
    )
    .slice(0, 7);
}

function renderResults() {
  const query = $('#spotlight-input').value.trim().toLowerCase();
  const panel = $('#results');
  panel.hidden = !query;
  if (!query) return;
  const results = findResults(query);
  selected = Math.max(0, Math.min(selected, results.length - 1));
  panel.innerHTML = results.length
    ? results
        .map(
          (r, i) =>
            `<button ${on(r.action, r.value)} class="${i === selected ? 'selected' : ''}">${iconFor(r.icon)}<span>${esc(r.title)}<small>${esc(r.detail)}</small></span></button>`,
        )
        .join('')
    : '<p class="empty">No results</p>';
}

export function initSpotlight() {
  addContextMenu('#app-grid .apps button', ({ dataset }) =>
    findApp(dataset.value) || systemApps[dataset.value] ? appMenu(dataset.value) : null,
  );
  addContextMenu('#results button[data-action="launch"]', ({ dataset }) => appMenu(dataset.value));
  addContextMenu('.store-row', (row) => (appOfRow(row) ? appMenu(appOfRow(row)) : null));
  registerActions({
    search: () => (mode === 'search' && layerIsOpen() ? closeLayer() : openSearch()),
    launcher: openLauncher,
    launch: (id) => (closeLayer(), runAction('dock:open', id)),
    'launcher:category': (id) => ((category = id), renderLauncher()),
  });
  document.addEventListener('input', (event) => {
    if (event.target.id !== 'spotlight-input') return;
    selected = 0;
    if (mode === 'apps') renderLauncher();
    else renderResults();
  });
  document.addEventListener('keydown', (event) => {
    if (event.target.id !== 'spotlight-input') return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && mode === 'search') {
      event.preventDefault();
      selected += step;
      renderResults();
      $('#results .selected')?.scrollIntoView({ block: 'nearest' });
    }
    if (event.key === 'Enter')
      $(mode === 'apps' ? '#app-grid .apps:last-child button' : '#results .selected')?.click();
  });
}
