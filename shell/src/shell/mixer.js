/** How loud each app is, and where sound comes out. For Control Center and System Settings. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { t } from '../core/language.js';
import { limited } from '../core/limited.js';
import { call, refreshStatus } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { appName, iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { systemApps } from '../data/system-apps.js';
import { idOfWindow } from '../data/window-owner.js';

/** { outputs, apps }, or null until it was asked for. */
let view = null;
let error = '';
const listeners = [];
export const onMixer = (listener) => listeners.push(listener);

/** The app behind a stream, by the names it gives itself: [id or null, its name]. */
export function ownerOf({ shell, names }) {
  if (shell) return [null, 'Universal OS'];
  for (const name of names) {
    const id = idOfWindow({ app: name });
    if (systemApps[id] || findApp(id)) return [id, appName(id)];
  }
  return [null, names.at(-1) ?? 'An app'];
}

/** An app can have several streams. They get one slider. */
export function byApp(streams) {
  const apps = new Map();
  for (const stream of streams) {
    const [id, name] = ownerOf(stream);
    const app = apps.get(name) ?? { id, name, streams: [], title: '', volume: 0, shell: false };
    app.streams.push(stream.id);
    app.volume = Math.max(app.volume, stream.muted ? 0 : (stream.volume ?? 0));
    app.shell ||= stream.shell;
    if (streams.length > 1 || stream.title !== 'Playback') app.title ||= stream.title ?? '';
    apps.set(name, app);
  }
  return [...apps.values()].toSorted((a, b) => a.name.localeCompare(b.name));
}

const isMoving = () => $('[data-mixer]:active');

/** System Settings knows the outputs already. */
export async function loadMixer({ onlyApps = false } = {}) {
  const before = JSON.stringify([view, error]);
  try {
    const [list, streams] = await Promise.all([
      onlyApps ? null : call('sound.list'),
      call('sound.apps'),
    ]);
    view = { outputs: list?.outputs ?? view?.outputs ?? [], apps: byApp(streams) };
    error = '';
  } catch ({ message }) {
    error = message;
  }
  // A new drawing would take the slider out of the hand.
  if (isMoving() || before === JSON.stringify([view, error])) return;
  listeners.forEach((listener) => listener());
}

const picture = ({ id, shell }) =>
  shell
    ? iconFor('settings')
    : id
      ? iconFor(id)
      : `<span class="no-icon">${symbol('volume')}</span>`;

/** One line with a slider for every app that plays something. */
export const appSliders = () =>
  (view?.apps ?? []).map(
    (app) =>
      `<div class="mixer-app">${picture(app)}<label><span dir="auto" data-ours>${esc(app.name)}</span><input type="range" min="0" max="100" data-mixer="${app.streams.join()}" value="${app.volume}" style="--value:${app.volume}%" aria-label="Volume of ${esc(app.name)}"></label></div>`,
  );

const outputs = () =>
  view.outputs
    .map(
      ({ key, name, plug, used }) =>
        `<button class="output" ${on('mixer:output', key)} aria-pressed="${used}"><i>${symbol(/head|ear|buds|phones/i.test(`${name} ${plug}`) ? 'headphones' : 'volume', 2)}</i><span dir="auto">${esc(plug ?? name ?? t('Unknown'))}${plug ? `<small dir="auto">${esc(name ?? '')}</small>` : ''}</span></button>`,
    )
    .join('');

/** The page of Control Center behind the slider for sound. */
export function mixerPage() {
  if (!view) return `<p>${error ? esc(error) : 'Searching…'}</p>`;
  const apps = appSliders();
  return `<h3>Output</h3>${outputs() || '<p>No sound output was found</p>'}<h3>Apps</h3>${apps.join('') || '<p>Nothing plays now</p>'}`;
}

const senders = new Map();
/** Each app has its own line to the bridge, or a fast hand would hold back the others. */
function send(streams, percent) {
  if (!senders.has(streams))
    senders.set(
      streams,
      limited((value) =>
        Promise.all(streams.split(',').map((id) => call('sound.app', Number(id), value))),
      ),
    );
  senders.get(streams)(percent);
}

export function initMixer() {
  document.addEventListener('input', ({ target }) => {
    const { mixer: streams } = target.dataset;
    if (!streams) return;
    const percent = Number(target.value);
    target.style.setProperty('--value', `${percent}%`);
    const app = view?.apps.find((one) => one.streams.join() === streams);
    if (app) app.volume = percent;
    send(streams, percent);
  });
  registerActions({
    'mixer:output': async (key) => {
      await call('sound.use', key).catch(({ message }) => (error = message));
      // Another profile of the sound card needs a moment.
      setTimeout(() => loadMixer().then(refreshStatus), 500);
    },
  });
}
