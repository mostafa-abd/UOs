import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { iconFor } from '../data/apps.js';
import { symbol } from '../art/icons.js';
import { catalog, deviceNames, findApp, rate, sources } from '../data/catalog.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { progress } from './installer.js';
import { navGroup, sidebarNav } from './ui.js';

const state = { section: 'discover', query: '' };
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
  if (prefs.installed.includes(app.id))
    return `<button class="get" ${on('launch', app.id)}>Open</button>`;
  if (rate(app).level !== 'no')
    return `<button class="get" ${on('install', app.id)} aria-label="Get ${app.name}">Get</button>`;
  if (!app.alternative) return '<button class="get" disabled>Unavailable</button>';
  return `<button class="get" ${on('store:find', app.alternative)}>See ${findApp(app.alternative).name}</button>`;
}

function row(app) {
  const { level, label, reason } = rate(app);
  return `<article class="store-row">${iconFor(app.id)}<div><b>${app.name}</b><span>${app.about}</span><small class="rating ${level}">${label}${reason ? ` · ${reason}` : ''}</small></div>${button(app)}</article>`;
}

function results() {
  const query = state.query.toLowerCase();
  const list = catalog.filter((app) =>
    query
      ? `${app.name} ${app.about}`.toLowerCase().includes(query)
      : state.section === 'discover' ||
        (state.section === 'installed'
          ? prefs.installed.includes(app.id)
          : app.source === state.section),
  );
  return list.length ? list.map(row).join('') : '<p class="empty">Nothing here yet</p>';
}

function hero() {
  if (state.section !== 'discover' || state.query) return '';
  return `<div class="hero"><div><small>One Store</small><h2>Apps from Linux, Windows, Android and the web</h2><p>Every app is rated for your computer before you install it.</p></div><div class="hero-icons">${['vlc', 'npp', 'gimp', 'wa', 'code', 'krita'].map(iconFor).join('')}</div></div>`;
}

function render() {
  const section = (id, name, icon) => ({
    action: 'store:section',
    value: id,
    name,
    icon: symbol(icon),
    selected: id === state.section && !state.query,
  });
  return {
    title: state.query
      ? 'Results'
      : state.section === 'discover'
        ? 'Discover'
        : (sources[state.section] ?? 'Installed'),
    className: 'store',
    sidebar: `<label class="search-field">${symbol('search', 2)}<input id="store-search" placeholder="Search" aria-label="Search the Store" value="${esc(state.query)}"></label>${sidebarNav(
      navGroup('', [
        section('discover', 'Discover', 'star'),
        section('installed', 'Installed', 'archive'),
      ]) +
        navGroup(
          'Sources',
          Object.entries(sources).map(([id, name]) => section(id, name, sourceIcon[id])),
        ),
    )}`,
    body: `${hero()}<p class="store-device">Rated for: ${deviceNames[prefs.memory]}, ${prefs.memory} GB. Sample ratings.</p><div class="store-grid" id="store-results">${results()}</div>`,
  };
}

export const store = {
  render,
  init() {
    registerActions({
      'store:section': (id) => {
        Object.assign(state, { section: id, query: '' });
        renderWindow('store');
      },
      'store:find': (id) => {
        runAction('layer:close', '');
        Object.assign(state, { section: 'discover', query: findApp(id).name });
        openWindow('store');
        renderWindow('store');
      },
    });
    document.addEventListener('input', (event) => {
      if (event.target.id !== 'store-search') return;
      const caret = event.target.selectionStart;
      state.query = event.target.value;
      renderWindow('store');
      const input = $('#store-search');
      input.focus();
      input.setSelectionRange(caret, caret);
    });
  },
};
