/** Settings > Default Apps: which app opens links and files of every kind. */
import { $, esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { patch } from '../core/patch.js';
import { symbol } from '../art/icons.js';
import { endsOf, kinds, namesOf, parts } from '../data/default-apps.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { pictureOf } from './open-with.js';
import { group, heading, intro, LOOKING, problem, row } from './settings-rows.js';

const names = Object.fromEntries(kinds);

/** What a browser shows, where no other apps are. */
const sample = (id, app, name) => ({ id, app, apps: [{ id: app, name, app, own: true }] });
const samples = [
  sample('browser', 'browser', 'Browser'),
  sample('mail', 'mail', 'Mail'),
  sample('calendar', 'calendar', 'Calendar'),
  sample('contacts', 'contacts', 'Contacts'),
  sample('photos', 'photos', 'Photos'),
  sample('music', 'music', 'Music'),
  sample('text', 'editor', 'Text Editor'),
  sample('terminal', 'terminal', 'Terminal'),
];

const state = { list: system ? null : samples, error: '', query: '', found: null };
let timer;

/** Where to look when no app is there for a kind. */
const none = (id) =>
  `<span class="value no-app">None yet <button class="text-button" ${on('window:open', 'store')} aria-label="Find an app for ${names[id] ?? 'this kind'} in the Store">Store…</button></span>`;

function choice(what, now, apps) {
  const labels = namesOf(apps);
  const app = apps.find(({ id }) => id === now);
  const options = apps.map(
    ({ id }, i) =>
      `<option value="${esc(id)}" ${id === now ? 'selected' : ''}>${esc(labels[i])}</option>`,
  );
  return `<span class="default-app">${app ? pictureOf(app) : ''}<label class="select"><select data-default="${esc(what)}" aria-label="App for ${esc(names[what] ?? what)}">${app ? '' : '<option value="" selected>Choose…</option>'}${options.join('')}</select>${symbol('select', 2.2)}</label></span>`;
}

const kindRow = ({ id, app, apps }) =>
  row(names[id] ?? id, apps.length ? choice(id, app, apps) : none(id));

const typeRow = ({ type, about, ends, app, apps }) =>
  row(
    esc(about),
    apps.length ? choice(type, app?.id, apps) : none(type),
    esc(endsOf(ends) || type),
  );

function results() {
  if (!state.query) return '';
  if (!state.found) return group(LOOKING);
  if (!state.found.length) return '<p class="empty">No file type has this ending or name.</p>';
  return group(...state.found.map(typeRow));
}

export function defaultsPane() {
  const head = intro(
    'defaults',
    'Choose the app that opens links and files throughout the system.',
  );
  if (state.error) return head + problem(state.error);
  if (!state.list) return head + group(LOOKING);
  const of = (id) => state.list.find((one) => one.id === id);
  const lists = parts.map(
    ([title, ids]) => heading(title) + group(...ids.map(of).filter(Boolean).map(kindRow)),
  );
  const search = system
    ? heading('Any other type of file') +
      `<label class="search-field defaults-search">${symbol('search', 2)}<input id="defaults-search" placeholder="File name ending, such as psd" aria-label="Search for a file type" value="${esc(state.query)}" autocomplete="off" spellcheck="false" maxlength="60"></label><div id="defaults-found">${results()}</div><p class="setting-note">A Windows program gets a copy of the file, and what it saves is written back to the file. Android apps can open links, but they cannot reach your files.</p>`
    : '<p class="setting-note">These are the apps that come with Universal OS. On an installed system, every installed app can be chosen here.</p>';
  return head + lists.join('') + search;
}

const draw = () => renderWindow('settings');
const showFound = () => {
  const node = $('#defaults-found');
  if (node) patch(node, results());
};

async function load() {
  try {
    state.list = await call('defaults.list');
    state.error = '';
  } catch ({ message }) {
    state.error = message;
  }
}

async function look() {
  const { query } = state;
  if (!query) return;
  const found = await call('defaults.search', query).catch(() => []);
  // A slow answer must not hide the one for the next letter.
  if (query === state.query) state.found = found;
}

export async function openDefaultsPane() {
  await Promise.all([load(), look()]);
  draw();
}

async function choose(what, id) {
  if (!id) return;
  try {
    await call('defaults.set', what, id);
  } catch ({ message }) {
    notify('settings', 'The app was not changed', message);
  }
  await openDefaultsPane();
}

export function initDefaultsPane() {
  document.addEventListener('change', ({ target }) => {
    if (target.dataset.default && system) choose(target.dataset.default, target.value);
  });
  document.addEventListener('input', ({ target }) => {
    if (target.id !== 'defaults-search') return;
    state.query = target.value.trim();
    clearTimeout(timer);
    if (!state.query) state.found = null;
    showFound();
    timer = setTimeout(() => look().then(showFound), 250);
  });
}
