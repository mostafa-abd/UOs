/** Focus: the modes, who gets through, their times, and what turns them on by itself. */
import { inRow } from '../core/language.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { DAYS, looks, modesOf } from '../data/focus-modes.js';
import { appName, iconFor } from '../data/apps.js';
import { activeFocus, focusText, onFocus } from '../shell/focus.js';
import { renderWindow, windows } from '../shell/windows.js';
import { button, group, heading, intro, menuRow, row, switchRow } from './settings-rows.js';
import { senders } from './notifications-pane.js';

let open = null;
const modes = () => modesOf(prefs.focusModes);
const openMode = () => modes().find((mode) => mode.id === open);

const change = (id, parts) =>
  setPref('focusModes', {
    ...prefs.focusModes,
    [id]: { ...prefs.focusModes[id], ...parts },
  });

const field = (name, key, value, more = '') =>
  `<input class="setting-field" data-focus="${key}" aria-label="${name}" value="${esc(value)}" ${more}>`;

const about = ({ timed, from, to, days, apps, people }) =>
  [
    timed && days.length
      ? `${from} to ${to}, ${days.length === 7 ? 'every day' : inRow(days.map((day) => DAYS[day]))}`
      : 'Turned on manually',
    apps.length || people.length ? `${apps.length + people.length} are allowed` : '',
  ]
    .filter(Boolean)
    .join(' · ');

const modeRow = (mode) => {
  const isOn = activeFocus()?.mode.id === mode.id;
  return row(
    `<span class="sender">${symbol(mode.look, 2)}<span>${esc(mode.name)}<small>${isOn ? focusText() : about(mode)}</small></span></span>`,
    `<span class="setting-buttons">${button('focus:edit', mode.id, open === mode.id ? 'Close' : 'Edit…')}<button class="switch" role="switch" aria-checked="${isOn}" aria-label="${esc(mode.name)}" ${on('focus:toggle', mode.id)}><i></i></button></span>`,
  );
};

const through = (list, action, name, icon = () => '') =>
  list.map((entry) =>
    row(
      `<span class="sender">${icon(entry)}<span dir="auto" data-ours>${esc(name(entry))}</span></span>`,
      `<button class="round-button" ${on(action, entry)} title="Remove" aria-label="Remove ${esc(name(entry))}">${symbol('close', 2)}</button>`,
    ),
  );

function editor(mode) {
  const { name, look, apps, people, urgent, timed, from, to, days, isOwn } = mode;
  const others = senders().filter(([id]) => !apps.includes(id));
  const nameOf = (id) => prefs.noticeSeen[id] ?? appName(id);
  return (
    heading(esc(name)) +
    group(
      ...(isOwn
        ? [
            row('Name', field('Name', 'name', name, 'maxlength="30"')),
            row(
              'Symbol',
              `<div class="look-choice">${looks.map((id) => `<button ${on('focus:look', id)} aria-pressed="${id === look}" aria-label="${id}">${symbol(id, 2)}</button>`).join('')}</div>`,
            ),
          ]
        : []),
      switchRow(
        'Turn on automatically',
        timed,
        on('focus:part', 'timed'),
        'If turned off manually, it waits for its next scheduled time',
      ),
      ...(timed
        ? [
            row(
              'Time',
              `<span class="setting-buttons">${field('From', 'from', from, 'type="time" required')}<span>to</span>${field('To', 'to', to, 'type="time" required')}</span>`,
              from === to ? 'Choose two different times' : '',
            ),
            row(
              'Days',
              `<div class="day-choice">${DAYS.map((day, at) => `<button ${on('focus:day', String(at))} aria-pressed="${days.includes(at)}" aria-label="${day}">${day.slice(0, 2)}</button>`).join('')}</div>`,
            ),
          ]
        : []),
    ) +
    heading('Allowed apps and people') +
    group(
      ...through(apps, 'focus:drop-app', nameOf, (id) => iconFor(id)),
      menuRow(
        'data-focus="app"',
        'Allow an app',
        [['', 'Choose…'], ...others.map(([id, label]) => [esc(id), esc(label)])],
        '',
      ),
      ...through(people, 'focus:drop-person', String),
      row(
        'Allow a person',
        field('Name of a person', 'person', '', 'placeholder="Name" maxlength="60"'),
        'Messages with this name in their title',
      ),
      switchRow(
        'Urgent messages',
        urgent,
        on('focus:part', 'urgent'),
        'Messages that an app marks as urgent',
      ),
    ) +
    (isOwn ? group(row('Delete this Focus', button('focus:delete', mode.id, 'Delete'))) : '')
  );
}

const reasons = [
  ['sharing', 'While the screen is shared or recorded', 'No one else sees your messages'],
  ['game', 'While a game fills the screen', ''],
  ['full', 'While any app fills the screen', ''],
];

export function focusPane() {
  const mode = openMode();
  return (
    intro('focus', 'Messages wait in Notification Center, without a banner and without a sound.') +
    group(...modes().map(modeRow), row('Your own', button('focus:new', '', 'New Focus…'))) +
    (mode ? editor(mode) : '') +
    heading('Do Not Disturb turns on automatically') +
    group(
      ...reasons.map(([id, name, detail]) =>
        switchRow(name, prefs.focusAuto[id], on('focus:auto', id), detail),
      ),
    )
  );
}

const redraw = () => windows.has('settings') && renderWindow('settings');

/** What is kept of a field. An empty name or a broken time changes nothing. */
function typed(key, value) {
  const mode = openMode();
  const text = value.trim();
  if (!mode || !text) return redraw();
  if (key === 'app') return change(mode.id, { apps: [...new Set([...mode.apps, text])] });
  if (key === 'person') return change(mode.id, { people: [...new Set([...mode.people, text])] });
  if (key === 'name') return change(mode.id, { name: text.slice(0, 30) });
  if (/^\d\d:\d\d$/.test(text)) change(mode.id, { [key]: text });
}

export function initFocusPane() {
  registerActions({
    'focus:edit': (id) => {
      open = open === id ? null : id;
      redraw();
    },
    'focus:new': () => {
      const used = Object.keys(prefs.focusModes).map((id) => Number(id.match(/^own(\d+)$/)?.[1]));
      open = `own${Math.max(0, ...used.filter(Boolean)) + 1}`;
      change(open, { name: 'My Focus', look: 'star' });
    },
    'focus:delete': (id) => {
      const { [id]: gone, ...rest } = prefs.focusModes;
      if (gone && activeFocus()?.mode.id === id) prefs.focus = false;
      open = null;
      setPref('focusModes', rest);
    },
    'focus:look': (look) => open && change(open, { look }),
    'focus:part': (part) => {
      const mode = openMode();
      if (mode) change(mode.id, { [part]: !mode[part] });
    },
    'focus:day': (at) => {
      const mode = openMode();
      const day = Number(at);
      const has = mode.days.includes(day);
      const days = has ? mode.days.filter((other) => other !== day) : [...mode.days, day];
      change(mode.id, { days: days.toSorted((a, b) => a - b) });
    },
    'focus:drop-app': (id) =>
      change(open, { apps: openMode().apps.filter((other) => other !== id) }),
    'focus:drop-person': (name) =>
      change(open, { people: openMode().people.filter((other) => other !== name) }),
    'focus:auto': (id) => setPref('focusAuto', { ...prefs.focusAuto, [id]: !prefs.focusAuto[id] }),
  });
  document.addEventListener('change', ({ target }) => {
    const { focus: key } = target.dataset;
    if (key) typed(key, target.value);
  });
  onFocus(redraw);
  onPrefChange((key) => key.startsWith('focus') && redraw());
}
