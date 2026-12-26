/** Mouse & Touchpad › Buttons: what each extra button of the mouse does. */
import { registerActions } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { split } from '../core/shortcuts.js';
import { call, onSystem, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { actionGroups, mouseButtons } from '../data/input-actions.js';
import { inputFacts, loadInput } from '../shell/input.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { keysButton, record, recorderNote } from './keys-recorder.js';
import { button, group, heading, row } from './settings-rows.js';
import { appChoices } from './shortcuts-pane.js';

const draw = () => renderWindow('settings');
const PATIENCE = 20_000;

/* ---------- Choosing an action ---------- */

const option = (id, name, now) =>
  `<option value="${esc(id)}" ${id === now ? 'selected' : ''}>${esc(name)}</option>`;

/** The kind of an action in the menu: "app:files" is "app", and "copy" is itself. */
export const kindOf = (act) => act.match(/^(app|press):/)?.[1] ?? act;

/**
 * A menu of everything that a button or a key can do. `attribute` says what it is for, `first`
 * holds the choices of its own as [[id, name]], and so does `keys`.
 */
export const actionMenu = (attribute, name, first, now, keys = []) =>
  `<label class="select"><select ${attribute} aria-label="${esc(name)}">${first.map(([id, label]) => option(id, label, now)).join('')}${[
    ...(keys.length ? [{ name: 'Another key', list: keys }] : []),
    ...actionGroups,
  ]
    .map(
      (part) =>
        `<optgroup label="${part.name}">${part.list.map(([id, label]) => option(id, label, now)).join('')}</optgroup>`,
    )
    .join(
      '',
    )}<optgroup label="Other">${option('app', 'Open an app', now)}${option('press', 'Press keys', now)}</optgroup></select>${symbol('select', 2.2)}</label>`;

export const appMenu = (attribute, now) =>
  `<label class="select"><select ${attribute} aria-label="App">${appChoices()
    .map(([id, name]) => option(id, name, now))
    .join('')}</select>${symbol('select', 2.2)}</label>`;

/** A reason why keys cannot be pressed for the user, or ''. */
export const problemWithKeys = (keys) =>
  split(keys).key ? '' : 'Press one more key, such as a letter.';

/* ---------- Buttons ---------- */

/** While it looks for a button: a timer. Then the button that was found. */
let looking = null;
let found = null;
/** Buttons whose keys were not pressed yet. */
const waiting = new Set();

function setButton(id, act) {
  waiting.delete(id);
  const next = { ...prefs.mouseButtons, [id]: act };
  if (!act) delete next[id];
  setPref('mouseButtons', next);
}

const recorderId = (id) => `mouse ${id}`;
const recordFor = (id) =>
  record(recorderId(id), (keys) => {
    if (keys && problemWithKeys(keys)) return problemWithKeys(keys);
    if (keys) setButton(id, `press:${keys}`);
    else setButton(id, '');
  });

function buttonRow(id) {
  const act = waiting.has(id) ? 'press:' : (prefs.mouseButtons[id] ?? '');
  const kind = kindOf(act);
  const more =
    kind === 'app'
      ? appMenu(`data-mouse-app="${id}"`, act.slice(4))
      : kind === 'press'
        ? keysButton(recorderId(id), 'mouse:keys', id, act.slice(6), 'Choose Keys')
        : '';
  const menu = actionMenu(`data-mouse-button="${id}"`, mouseButtons[id], [['', 'Standard']], kind);
  return `<div class="mouse-button" ${found === id ? 'data-found' : ''}>${row(
    mouseButtons[id],
    `<span class="shortcut-keys">${more}${menu}</span>`,
    recorderNote(recorderId(id)),
  )}</div>`;
}

export function mouseButtonsPart() {
  const known = new Set([
    ...inputFacts().buttons,
    ...Object.keys(prefs.mouseButtons),
    ...(found ? [found] : []),
  ]);
  const list = Object.keys(mouseButtons).filter((id) => known.has(id));
  const isChanged = Object.keys(prefs.mouseButtons).length > 0;
  return (
    heading('Buttons') +
    group(
      ...list.map(buttonRow),
      row(
        looking ? 'Press a button on your mouse…' : 'Which button is which?',
        `<span class="setting-buttons">${isChanged ? button('mouse:restore', '', 'Restore Defaults') : ''}${button('mouse:find', '', looking ? 'Cancel' : 'Find a Button')}</span>`,
        looking
          ? 'Any button except the left and the right one. Some wheels can also be pushed to the side.'
          : list.length
            ? ''
            : 'No additional buttons were found on a mouse.',
      ),
    ) +
    `<p class="setting-note">The left and the right button are not changed. ${system ? 'The choice applies to every mouse and to every app.' : 'Other buttons work on Universal OS, not in a browser.'}</p>`
  );
}

function stopLooking() {
  if (!looking) return;
  clearTimeout(looking);
  looking = null;
  if (system) call('keyboard.listen', '').catch(() => {});
  draw();
}

function look() {
  if (looking) return stopLooking();
  found = null;
  looking = setTimeout(stopLooking, PATIENCE);
  if (system)
    call('keyboard.listen', 'button').catch(({ message }) => {
      stopLooking();
      notify('settings', 'The mouse does not respond', message);
    });
  draw();
}

function onFound(id) {
  if (!looking || !mouseButtons[id]) return;
  clearTimeout(looking);
  looking = null;
  found = id;
  draw();
  document.querySelector('.mouse-button[data-found]')?.scrollIntoView({ block: 'nearest' });
}

export const openMouseButtons = () => loadInput().then(draw);

export function initMouseButtons() {
  registerActions({
    'mouse:keys': recordFor,
    'mouse:find': look,
    'mouse:restore': () => (waiting.clear(), setPref('mouseButtons', {})),
  });
  onSystem('button', onFound);
  // The browser only knows these by their numbers.
  if (!system)
    document.addEventListener('pointerdown', (event) => {
      const id = { 1: 'middle', 3: 'side', 4: 'extra' }[event.button];
      if (!looking || !id) return;
      event.preventDefault();
      onFound(id);
    });
  document.addEventListener('change', ({ target }) => {
    const { mouseButton, mouseApp } = target.dataset;
    if (mouseApp) return setButton(mouseApp, `app:${target.value}`);
    if (!mouseButton) return;
    if (target.value === 'app') return setButton(mouseButton, 'app:files');
    if (target.value !== 'press') return setButton(mouseButton, target.value);
    waiting.add(mouseButton);
    recordFor(mouseButton);
  });
}
