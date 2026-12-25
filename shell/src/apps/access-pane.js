/** App Permissions: every app that was added, and what it may do. */
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { appsWithRights, facts, ownerOf, rowsOf } from '../data/access.js';
import { appName, iconFor } from '../data/apps.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import {
  button,
  group,
  intro,
  LOOKING,
  menuRow,
  problem,
  row,
  switchRow,
  value,
} from './settings-rows.js';

let app = null;
let rights = null;
let error = '';

const draw = () => renderWindow('settings');

const kinds = { linux: 'Linux', web: 'Web app', windows: 'Windows', android: 'Android' };

export function accessPane() {
  const head = intro('access', 'What each app may see and use. Apps of the system are not listed.');
  const rows = appsWithRights().map(
    (id) =>
      `<button class="setting start-app" ${on('access:open', id)}>${iconFor(id)}<span dir="auto">${esc(appName(id))}<small>${kinds[ownerOf(id)[0]]}</small></span><span class="value">›</span></button>`,
  );
  return `${head}${group(...(rows.length ? rows : [value('No app was added yet', '')]))}${group(
    row(
      'Recording the screen',
      '<span class="value short">Asks each time</span>',
      'You choose what an app sees, and a red sign stays in the menu bar as long as it does',
    ),
    row(
      'Notifications',
      button('settings:open', 'notifications', 'Open…'),
      'Which apps may show messages',
    ),
  )}`;
}

export function accessOnePane() {
  if (!app || !ownerOf(app)) return accessPane();
  const [kind] = ownerOf(app);
  const head = `<div class="group intro">${iconFor(app)}<h2 dir="auto">${esc(appName(app))}</h2><p>${facts[kind]}</p></div>`;
  if (kind === 'android')
    return `${head}${problem(error)}${group(row('Its permissions', button('access:android', app, 'Open in Android…'), 'Camera, microphone, contacts and more'))}`;
  if (!system) return head + group(value('Permissions', 'Shown on a real computer'));
  if (error) return `${head}${problem(error)}`;
  if (!rights) return head + group(LOOKING);
  const rows = rowsOf(kind, rights).map(({ right, name, detail, isOn, answer }) =>
    answer
      ? menuRow(
          `data-access="${right}"`,
          name,
          [
            ['ask', 'Ask'],
            ['yes', 'Allow'],
            ['no', 'Never'],
          ],
          answer,
          detail,
        )
      : switchRow(name, isOn, on('access:switch', right), esc(detail)),
  );
  return `${head}${group(...(rows.length ? rows : [value('It asks for nothing', '')]))}<p class="setting-note">A change counts from the next start of the app. An app that misses something may not work any more, and turning it on again brings it back.</p>`;
}

async function set(right, answer) {
  const before = rights;
  rights = { ...rights, [right]: answer };
  draw();
  try {
    rights = await call('rights.set', ...ownerOf(app), right, answer);
  } catch ({ message }) {
    rights = before;
    notify('settings', 'The permission was not changed', message);
  }
  draw();
}

export async function openAccessPane(id) {
  if (id !== 'access-app' || !app || !system) return;
  const mine = app;
  const [kind] = ownerOf(app);
  rights = null;
  error = '';
  if (kind === 'android') return;
  try {
    const answer = await call('rights.of', ...ownerOf(mine));
    if (mine === app) rights = answer;
  } catch ({ message }) {
    if (mine === app) error = message;
  }
  draw();
}

export function initAccessPane() {
  registerActions({
    'access:open': (id) => {
      app = id;
      runAction('settings:open', 'access-app');
    },
    'access:switch': (right) => set(right, !rights[right]),
    'access:android': (id) =>
      call('rights.of', ...ownerOf(id)).catch(({ message }) => {
        error = message;
        draw();
      }),
  });
  document.addEventListener('change', ({ target }) => {
    if (target.dataset.access) set(target.dataset.access, target.value);
  });
}
