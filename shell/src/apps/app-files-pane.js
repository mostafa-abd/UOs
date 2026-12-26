/** Files and Photos in Privacy & Security: which app reaches which files of the person. */
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { t } from '../core/language.js';
import { call, system } from '../core/system.js';
import { imageIcon, letterIcon } from '../art/icons.js';
import {
  firstPlaces,
  fixed,
  folders,
  isOwnFolder,
  kinds,
  placeName,
  reachText,
  samples,
  seesPictures,
  ways,
  withPictures,
  withPlace,
} from '../data/app-files.js';
import { appName, iconFor } from '../data/apps.js';
import { fileUrl } from '../data/live-apps.js';
import { appsWithRights, ownerOf } from '../data/permissions.js';
import { notify } from '../shell/notifications.js';
import { renderWindow, windows } from '../shell/windows.js';
import { chooseFolder } from './file-dialog.js';
import {
  button,
  group,
  heading,
  intro,
  LOOKING,
  menuRow,
  problem,
  row,
  switchRow,
  value,
} from './settings-rows.js';

let known = system ? null : samples;
let error = '';
/** The app whose page is open, as "kind id". */
let open = '';

const draw = () => windows.has('settings') && renderWindow('settings');

async function load() {
  if (!system) return;
  try {
    known = await call('files.reach');
    error = '';
  } catch ({ message }) {
    error = message;
  }
  draw();
}

const picture = ({ name, icon }) =>
  icon ? imageIcon(esc(fileUrl(icon))) : letterIcon(name, '#8e8e93');

/** All apps that were added: { key, kind, id, name, icon, reach, places, problem }. */
function all() {
  const shell = appsWithRights().map((app) => {
    const [kind, id] = ownerOf(app);
    const own = kind === 'linux' ? known.linux[id] : { reach: 'none', problem: fixed[kind] };
    // It was removed a moment ago.
    if (!own) return null;
    return { ...own, kind, id, app, name: appName(app), icon: iconFor(app), made: kind };
  });
  const programs = known.programs.map((program) => ({
    ...program,
    kind: 'program',
    icon: picture(program),
  }));
  return [...shell.filter(Boolean), ...programs]
    .map((app) => ({ ...app, key: `${app.kind} ${app.id}` }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

const find = (key) => known && all().find((app) => app.key === key);

const nameOf = ({ icon, name, made }) =>
  `${icon}<span dir="auto">${esc(name)}<small>${kinds[made]}</small></span>`;

const start = (id, text) =>
  intro(id, text) + (error ? problem(error) : known ? '' : group(LOOKING));

export function appFilesPane() {
  const head = start(
    'app-files',
    'Which files each app may see and change. A file that you open with an app is always available to it.',
  );
  if (!known) return head;
  const rows = all().map(
    (app) =>
      `<button class="setting start-app" ${on('app-files:open', app.key)}>${nameOf(app)}<span class="value">${esc(reachText(app, t))} ›</span></button>`,
  );
  return `${head}${group(...(rows.length ? rows : [value('No app was added yet', '')]))}<p class="setting-note">Apps that are part of the system, such as Files, Photos and Brave, are not listed. They reach all files.</p>`;
}

export function appPhotosPane() {
  const head = start(
    'app-photos',
    'Which apps may see your Pictures folder. A picture that you open with an app is always available to it.',
  );
  if (!known) return head;
  const apps = all();
  const rows = apps
    .filter((app) => !app.problem)
    .map(
      (app) =>
        `<div class="setting start-app">${nameOf(app)}<button class="switch ${seesPictures(app) ? 'on' : ''}" role="switch" aria-checked="${seesPictures(app)}" aria-label="${esc(app.name)}" ${on('app-files:pictures', app.key)}><i></i></button></div>`,
    );
  const others = apps
    .filter((app) => app.problem)
    .map((app) => `<div class="setting start-app">${nameOf(app)}${whatOther(app)}</div>`);
  return `${head}${group(...(rows.length || others.length ? rows : [value('No app was added yet', '')]))}${others.length ? heading('Cannot be changed here') + group(...others) : ''}<p class="setting-note">An app that reaches all files keeps the other folders when you turn it off here. A change counts from the next start of the app.</p>`;
}

const whatOther = (app) =>
  `<span class="value">${app.reach === 'all' ? 'All files' : 'Only the files that you open with it'}</span>`;

/* ---------- One app ---------- */

const notes = {
  linux:
    'A change counts from the next start of the app. An app that misses something may no longer work properly, and “All files” restores the access.',
  program:
    'A change counts from the next start of the app. With a limit, the app gets a hidden place of its own and does not see the settings of other apps. Save your files in the folders that are on, because what it saves elsewhere stays in that hidden place. The limit also counts when you type its name in the Terminal, but not when you type the whole path of the program.',
};

export function appReachPane() {
  if (!known) return start('app-files', 'Which files this app may see and change.');
  const app = find(open);
  if (!app) return appFilesPane();
  const head = `<div class="group intro">${app.icon}<h2 dir="auto">${esc(app.name)}</h2><p>${esc(reachText(app, t))}</p></div>`;
  if (app.problem)
    return `${head}${group(row(app.kind === 'program' ? 'This app cannot have a limit' : 'This cannot be changed', '', esc(app.problem)))}`;
  const { reach, places } = app;
  const menu = menuRow('data-app-files="reach"', 'It may open', ways, reach);
  const list =
    reach !== 'some'
      ? ''
      : heading('Folders') +
        group(
          ...folders.map(([place, name]) =>
            switchRow(name, places.includes(place), on('app-files:place', place)),
          ),
          ...places
            .filter(isOwnFolder)
            .map((place) =>
              row(
                `<span dir="auto" data-ours>${esc(placeName(place))}</span>`,
                button('app-files:remove', place, 'Remove'),
              ),
            ),
          row('Another folder', button('app-files:add', '', 'Add…')),
        );
  const way = app.getsOut
    ? group(
        row(
          'This app can bypass the limit',
          button('permissions:open', app.app, 'Permissions…'),
          'It may start programs outside its own space, and those can access all files. Turn that off in its permissions',
        ),
      )
    : '';
  return `${head}${error ? problem(error) : ''}${group(menu)}${list}${way}<p class="setting-note">${notes[app.kind]}</p>`;
}

async function change(key, next) {
  const app = find(key);
  if (!app) return;
  if (!system) {
    Object.assign(known.programs.find(({ id }) => id === app.id) ?? {}, next);
    return draw();
  }
  try {
    known = await call('files.set-reach', app.kind, app.id, next.reach, next.places);
  } catch ({ message }) {
    notify('settings', 'The files of this app were not changed', message);
  }
  draw();
}

async function add() {
  const key = open;
  const path = await chooseFolder('', 'Choose');
  const app = path && find(key);
  if (app) change(key, withPlace(app, path.startsWith('/') ? path : `~/${path}`, true));
}

export const openAppFilesPane = load;

export function initAppFilesPane() {
  registerActions({
    'app-files:open': (key) => {
      open = key;
      runAction('settings:open', 'app-reach');
    },
    'app-files:pictures': (key) => {
      const app = find(key);
      if (app) change(key, withPictures(app, !seesPictures(app)));
    },
    'app-files:place': (place) => {
      const app = find(open);
      if (app) change(open, withPlace(app, place, !app.places.includes(place)));
    },
    'app-files:remove': (place) => {
      const app = find(open);
      if (app) change(open, withPlace(app, place, false));
    },
    'app-files:add': add,
  });
  document.addEventListener('change', ({ target }) => {
    if (target.dataset.appFiles !== 'reach') return;
    change(open, { reach: target.value, places: target.value === 'some' ? firstPlaces : [] });
  });
}
