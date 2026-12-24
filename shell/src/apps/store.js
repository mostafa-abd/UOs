import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { iconFor } from '../data/apps.js';
import { symbol } from '../art/icons.js';
import { computerKnown, computerMemory } from '../data/computer.js';
import {
  canStart,
  catalog,
  deviceNames,
  findApp,
  rate,
  storeOf,
  versionName,
  wayOf,
  ways,
} from '../data/catalog.js';
import { accept, canSearch, realStores, searchStore } from '../data/live-apps.js';
import { updateApps } from '../data/real-apps.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { needsSetup, progress } from './installer.js';
import { androidRows, readAndroid } from './android-apps.js';
import { leaving } from './removal.js';
import { readSupport, supportRow } from './windows-programs.js';
import { navGroup, sidebarNav } from './ui.js';

const state = { section: 'discover', query: '' };
/** Results from the real catalogs, by section: `null` while it searches, an error or a list. */
const live = { query: '', lists: {} };
/** Official web apps from our own list, on Universal OS only. */
let webShelf = [];
/** What the last update of all apps came to. */
let updateState = '';
let timer;
const sourceIcon = {
  linux: 'linux',
  windows: 'windowsApp',
  android: 'android',
  web: 'web',
  apple: 'apple',
};

function button(app) {
  if (progress.has(app.id)) {
    return `<span class="progress-ring" data-progress="${app.id}" style="--done:${progress.get(app.id)}%" role="progressbar" aria-label="Installing"></span>`;
  }
  if (leaving.has(app.id)) return '<button class="get" disabled>Removing…</button>';
  if (prefs.installed.includes(app.id)) {
    const open = `<button class="get" ${on(system ? 'app:open' : 'launch', app.id)}>Open</button>`;
    // Real apps have no window in the shell, so the way out is here.
    return system && state.section === 'installed'
      ? `${open}<button class="get" ${on('uninstall:ask', app.id)} aria-label="Remove ${app.name}">Remove</button>`
      : open;
  }
  if (system && !app.unsupported) {
    return `<button class="get" ${on(canStart(app) ? 'install' : 'install:choose', app.id)} aria-label="Get ${app.name}">Get</button>`;
  }
  if (rate(app).level !== 'no') {
    const label = needsSetup(app) ? ways[wayOf(app)].setup.button : 'Get';
    return `<button class="get" ${on(app.live ? 'install:choose' : 'install', app.id)} aria-label="${label} ${app.name}">${app.live ? 'Get' : label}</button>`;
  }
  if (!app.alternative) return '<button class="get" disabled>Unavailable</button>';
  return `<button class="get" ${on('store:find', app.alternative)}>See ${findApp(app.alternative).name}</button>`;
}

/** Apps from the App Store say which version runs here, before their own device is mentioned. */
function status(app) {
  if (!app.live || app.source !== 'apple') return rate(app);
  if (system && !canStart({ way: app.best ?? app.way })) return rate(app);
  if (app.best)
    return {
      level: 'ok',
      label: versionName(app.best),
      reason: ways[app.best].short ?? ways[app.best].reason,
    };
  return { level: '', label: 'Get looks for a version that runs here', reason: '' };
}

function row(app) {
  const { level, label, reason } = status(app);
  return `<article class="store-row">${iconFor(app.id)}<div><b>${app.name}</b><span>${app.about}</span><small class="rating ${level}">${label}${reason ? ` · ${reason}` : ''}</small></div>${button(app)}</article>`;
}

/** Ways that need something of the user's, and whether it is there. */
const devices = () =>
  Object.entries(ways)
    .filter(([, way]) => way.setup)
    .map(([id, { setup }]) => {
      const { name, icon, text, button: label, memory = 0 } = setup;
      const ready = prefs.connected.includes(id);
      const fits = computerMemory() >= memory;
      const status = system
        ? 'Not ready in this version'
        : ready
          ? 'Ready'
          : fits
            ? 'Not set up'
            : `Not for this computer · needs ${memory} GB`;
      const action = ready
        ? `<button class="get" ${on('setup:remove', id)}>${id === 'windowsSpace' ? 'Remove' : 'Disconnect'}</button>`
        : `<button class="get" ${fits ? on('setup:ask', id) : 'disabled'}>${fits ? label : 'Unavailable'}</button>`;
      return `<article class="store-row store-way"><span class="way-icon">${symbol(icon)}</span><div><b>${name}</b><span>${text}</span><small class="rating ${ready ? 'ok' : fits ? '' : 'no'}">${status}</small></div>${action}</article>`;
    })
    .join('');

const isStore = (section) => Object.hasOwn(storeOf, section);

/** Asks the real stores a moment after the last key. Each answer shows as soon as it is there. */
function searchLive() {
  clearTimeout(timer);
  const query = state.query.trim();
  const sections = Object.keys(storeOf).filter(
    (id) => storeOf[id].search && (!isStore(state.section) || id === state.section),
  );
  Object.assign(live, { query, lists: {} });
  if (!canSearch() || query.length < 2) return;
  sections.forEach((id) => (live.lists[id] = null));
  timer = setTimeout(() => {
    for (const id of sections) {
      searchStore(storeOf[id].search, query)
        .catch(({ message }) => new Error(message))
        .then((list) => {
          if (live.query !== query || !(id in live.lists)) return;
          live.lists[id] = list;
          showResults();
        });
    }
  }, 450);
}

function liveResults() {
  return Object.entries(live.lists)
    .map(([id, list]) => {
      const { name } = storeOf[id];
      const body =
        list === null
          ? '<p class="empty">Searching…</p>'
          : list instanceof Error
            ? `<p class="empty">${system ? esc(list.message) : 'This store did not answer. Check the network.'}</p>`
            : list.length
              ? list.map(row).join('')
              : '<p class="empty">Nothing with this name</p>';
      return `<h3>${name}</h3>${body}`;
    })
    .join('');
}

function results() {
  const query = state.query.trim().toLowerCase();
  const { section } = state;
  if (!query && section === 'devices') return devices();
  const real = storeOf[section]?.real;
  const shown = new Set(
    Object.values(live.lists)
      .flatMap((list) => (Array.isArray(list) ? list : []))
      .map(({ id }) => id),
  );
  const list = [...catalog, ...webShelf].filter((app) =>
    query
      ? `${app.name} ${app.about}`.toLowerCase().includes(query) &&
        (!isStore(section) || app.source === section) &&
        // On Universal OS the samples are the real apps, so one row is enough.
        !(system && shown.has(app.id))
      : section === 'discover'
        ? !app.shelf && !Object.values(storeOf).some((store) => store.real === app.id)
        : section !== 'installed' && app.source === section && app.id !== real,
  );
  if (section === 'installed' && !query) list.push(...prefs.installed.map(findApp).filter(Boolean));
  const found = liveResults();
  const samples = list.map((app) => row(system ? findApp(app.id) : app)).join('');
  if (query && found)
    return `${samples ? `<h3>${system ? 'Suggestions' : 'Samples'}</h3>${samples}` : ''}${found}`;
  return samples || '<p class="empty">Nothing here yet</p>';
}

const showResults = () => {
  const grid = $('#store-results');
  if (grid) grid.innerHTML = results();
};

/** The top of a store: what it is, a search of its own, and the store of the maker itself. */
function storeHead() {
  const { section, query } = state;
  if (!isStore(section)) return '';
  const { name, real, search } = storeOf[section];
  const field =
    search && canSearch()
      ? `<label class="search-field">${symbol('search', 2)}<input data-store-search="${section}" placeholder="Search ${name}" aria-label="Search ${name}" value="${esc(query)}"></label>`
      : '';
  const rows = { windows: supportRow, android: androidRows }[section];
  const support = system && rows && !query ? rows() : '';
  return `${field}${support}${real && !query ? `<div class="store-real">${row(findApp(real))}</div>` : ''}`;
}

/** Real apps are updated together. Web apps are always new. */
const updates = () =>
  system && state.section === 'installed' && prefs.installed.length
    ? `<p class="store-device"><button class="get" ${updating() ? 'disabled' : on('store:update')}>Update All</button> <span id="store-update">${esc(updateState)}</span></p>`
    : '';
const updating = () => updateState.startsWith('Updating');

async function updateAll() {
  if (updating()) return;
  const show = (text) => {
    updateState = text;
    const place = $('#store-update');
    if (place) place.textContent = text;
  };
  show('Updating… Looking for new versions');
  renderWindow('store');
  try {
    await updateApps((percent) => show(`Updating… ${percent}%`));
    show('Your apps are up to date.');
  } catch ({ message }) {
    show(`The update did not finish: ${message}`);
  }
  renderWindow('store');
}

function hero() {
  if (state.section !== 'discover' || state.query) return '';
  return `<div class="hero"><div><small>One Store</small><h2>Apps from every system, in one place</h2><p>${system ? 'Linux apps and web apps install here today. Many Windows programs run when you open their installer in Files, and Android apps run in an Android of their own. The App Store shows which apps have a version for this computer.' : 'The Store picks the best way to run each app and rates it for your computer.'}</p></div><div class="hero-icons">${['vlc', 'npp', 'gimp', 'wa', 'code', 'krita'].map(iconFor).join('')}</div></div>`;
}

function render() {
  const section = (id, name, icon) => ({
    action: 'store:section',
    value: id,
    name,
    icon: symbol(icon),
    selected: id === state.section && (!state.query || isStore(id)),
  });
  return {
    title:
      state.query && !isStore(state.section)
        ? 'Results'
        : state.section === 'discover'
          ? 'Discover'
          : state.section === 'devices'
            ? 'Your devices'
            : (storeOf[state.section]?.name ?? 'Installed'),
    className: 'store',
    sidebar: `<label class="search-field">${symbol('search', 2)}<input id="store-search" placeholder="Search" aria-label="Search the Store" value="${isStore(state.section) ? '' : esc(state.query)}"></label>${sidebarNav(
      navGroup('', [
        section('discover', 'Discover', 'star'),
        section('installed', 'Installed', 'archive'),
        section('devices', 'Your devices', 'laptop'),
      ]) +
        navGroup(
          'Stores',
          Object.entries(storeOf).map(([id, { name }]) => section(id, name, sourceIcon[id])),
        ),
    )}`,
    body: `${hero()}${storeHead()}${system ? updates() || '<p class="store-device">Apps have not been tested on Universal OS yet.</p>' : `<p class="store-device">Rated for: ${deviceNames[prefs.memory]}, ${prefs.memory} GB. Sample ratings.</p>`}<div class="store-grid" id="store-results">${results()}</div>`,
  };
}

export const store = {
  render,
  init() {
    realStores?.then(({ webCatalog }) => {
      const known = new Set(catalog.map(({ id }) => id));
      webShelf = webCatalog
        .flatMap(accept)
        .filter(({ id }) => !known.has(id))
        .map((app) => ({ ...app, shelf: true }));
      renderWindow('store');
    });
    computerKnown.then(() => system && renderWindow('store'));
    registerActions({
      'store:update': updateAll,
      'store:section': (id) => {
        Object.assign(state, { section: id, query: '' });
        searchLive();
        renderWindow('store');
        if (id === 'windows') readSupport();
        if (id === 'android') readAndroid();
      },
      'store:open': (id) => {
        runAction('layer:close', '');
        openWindow('store');
        runAction('store:section', id);
      },
      'store:find': (id) => {
        runAction('layer:close', '');
        Object.assign(state, { section: 'discover', query: findApp(id).name });
        openWindow('store');
        renderWindow('store');
      },
    });
    document.addEventListener('input', ({ target }) => {
      const own = target.dataset.storeSearch;
      if (target.id !== 'store-search' && !own) return;
      const caret = target.selectionStart;
      // The field in the sidebar searches every store.
      Object.assign(state, { section: own ?? 'discover', query: target.value });
      searchLive();
      renderWindow('store');
      const input = $(own ? `[data-store-search="${own}"]` : '#store-search');
      input.focus();
      input.setSelectionRange(caret, caret);
    });
  },
};
