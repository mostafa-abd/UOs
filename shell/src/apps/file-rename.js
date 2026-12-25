/** Other names: for many items at once, for apps, and for what keeps its name. */
import { registerActions } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { patch } from '../core/patch.js';
import { appName, firstName, iconFor, plainName } from '../data/apps.js';
import { setAppLook } from '../data/app-looks.js';
import {
  batchDefaults,
  batchWays,
  newNames,
  problemWith,
  splitName,
  stepsOf,
} from '../data/batch-names.js';
import {
  findItem,
  folders,
  holderOf,
  isEntry,
  LAUNCHER,
  renameItem,
  titleOf,
} from '../data/folders.js';
import { ask, askName, cancel, give, initAsk, show } from './file-ask.js';

/** So many names are drawn while somebody types. All of them are checked. */
const SHOWN = 100;

/* ---------- Many at once ---------- */

let items = [];
let others = [];
/** What was chosen the last time is there again. */
let wish = { ...batchDefaults };

const options = (list, chosen) =>
  list
    .map(
      ([value, label]) =>
        `<option value="${value}" ${String(value) === String(chosen) ? 'selected' : ''}>${label}</option>`,
    )
    .join('');
const field = (name, label, hint = '') =>
  `<label data-for="${name}"><span>${label}</span><input name="${name}" dir="auto" autocomplete="off" spellcheck="false" maxlength="120" placeholder="${hint}" value="${esc(wish[name])}"></label>`;
const pick = (name, label, list) =>
  `<label data-for="${name}"><span>${label}</span><select name="${name}">${options(list, wish[name])}</select></label>`;

const partsOf = {
  replace: ['find', 'put'],
  add: ['text', 'where'],
  number: ['base', 'start', 'places'],
  case: ['letters'],
};

function valuesOf({ elements: at }) {
  const names = ['way', 'find', 'put', 'text', 'where', 'base', 'start', 'places', 'letters'];
  return Object.fromEntries(names.map((name) => [name, at[name].value]));
}

function draw() {
  const form = $('.batch-names');
  wish = valuesOf(form);
  const names = newNames(items, wish);
  const problem = problemWith(items, names, others);
  const changes = names.filter((name, i) => name !== items[i].name).length;
  for (const label of form.querySelectorAll('[data-for]'))
    label.hidden = !['way', ...partsOf[wish.way]].includes(label.dataset.for);
  const rows = items.slice(0, SHOWN).map(({ name }, i) => {
    const isNew = names[i] !== name;
    return `<div class="${isNew ? 'new' : ''}"><span dir="auto">${esc(name)}</span><span dir="auto">${esc(names[i])}</span></div>`;
  });
  if (items.length > SHOWN)
    rows.push(`<p class="empty">And ${items.length - SHOWN} more items</p>`);
  patch($('section', form), rows.join(''));
  $('.problem', form).textContent = changes ? problem : '';
  $('.primary', form).disabled = Boolean(problem) || !changes;
  $('.primary', form).textContent = changes
    ? `Rename ${changes} Item${changes === 1 ? '' : 's'}`
    : 'Rename';
}

/** Asks for the new names of several items: [{ ref, name }] in the order to do it, or null. */
export async function askNames(refs) {
  const found = refs.map(findItem);
  // What was chosen in a search can lie in several folders.
  const places = [...new Set(refs.map(holderOf))].filter((place) => folders[place]);
  const paths = new Set(found.map(({ path }) => path).filter(Boolean));
  // The end of a launcher is not shown, so it is no part of the name here either.
  items = found.map((item) => ({ name: titleOf(item), isFolder: item.kind === 'folder' }));
  others = places
    .flatMap((place) => [...folders[place].items, ...(folders[place].hidden ?? [])])
    .filter((item) => !found.includes(item) && !paths.has(item.path))
    .map(titleOf);
  const answered = show(
    `<form class="dialog batch-names glass thick" data-form="batch-names" role="dialog" aria-label="Rename ${refs.length} items" novalidate><h2>Rename ${refs.length} Items</h2><div class="fields">${pick('way', 'How', batchWays)}${field('find', 'Find')}${field('put', 'Replace with', 'Nothing')}${field('text', 'Text')}${pick(
      'where',
      'Where',
      [
        ['after', 'After the name'],
        ['before', 'Before the name'],
      ],
    )}${field('base', 'Name', 'Holiday')}<label data-for="start"><span>First number</span><input name="start" type="number" min="0" max="999999" value="${esc(wish.start)}"></label>${pick(
      'places',
      'Digits',
      [
        [1, '1, 2, 3'],
        [2, '01, 02, 03'],
        [3, '001, 002, 003'],
        [4, '0001, 0002, 0003'],
      ],
    )}${pick('letters', 'Letters', [
      ['words', 'Every Word Begins Large'],
      ['first', 'Only the first letter'],
      ['lower', 'all small'],
      ['upper', 'ALL LARGE'],
    ])}</div><section></section><p class="problem" role="alert"></p><div>${cancel}<button class="primary">Rename</button></div></form>`,
  );
  draw();
  const names = await answered;
  if (!names) return null;
  const steps = stepsOf(
    items.map(({ name }) => name),
    names,
  );
  const full = (index, name) => (isEntry(found[index]) ? `${name}${LAUNCHER}` : name);
  return steps.map(({ index, name }) => ({ ref: refs[index], name: full(index, name) }));
}

/** Does the steps one after the other. `batch` collects them, so that one undo takes all back. */
export async function renameAll(steps, batch) {
  for (const { ref, name } of steps) await renameItem(ref, name, batch);
}

/* ---------- One item ---------- */

/**
 * The end of a name decides which app opens a file, so another one is asked about. Answers with
 * the name to use, or null.
 */
export async function askEnd(item, name) {
  if (item.kind === 'folder' || isEntry(item)) return name;
  const [, before] = splitName(item.name);
  const [body, after] = splitName(name);
  if (!before || before.toLowerCase() === after.toLowerCase()) return name;
  const answer = await ask(
    after ? `Change the end from “${before}” to “${after}”?` : `Remove the end “${before}”?`,
    'The end of the name says what kind of file this is. With another one it may open in another app, or not at all.',
    [
      ['use', after ? `Use ${esc(after)}` : 'Remove It'],
      ['keep', `Keep ${esc(before)}`],
    ],
  );
  if (!answer) return null;
  return answer === 'use' ? name : body + before;
}

export const askOther = (name) =>
  ask(`“${name}” is here already`, 'Another item in this folder has this name.', [
    ['', 'Choose Another Name'],
  ]);

/* ---------- Apps ---------- */

/** Gives an app another name on this computer. An empty name brings the first one back. */
export const nameApp = (id, name) => setAppLook(id, { name: name === firstName(id) ? '' : name });

async function askAppName(id) {
  const isChanged = appName(id) !== firstName(id);
  const name = await askName({
    art: iconFor(id),
    title: `Rename “${plainName(id)}”`,
    text: 'You see this name in the Dock, in Apps, in search and in the menu bar. The app itself is not changed.',
    value: plainName(id),
    reset: isChanged ? 'Use the First Name Again' : '',
  });
  if (name !== null) nameApp(id, name);
}

/* ---------- What keeps its name ---------- */

/** A folder that every user has. Says why it stays, and what can be done instead. */
export async function explainFixed(ref, makeAlias) {
  const { name } = findItem(ref);
  const answer = await ask(
    `“${name}” keeps its name`,
    'Apps save files in this folder and look for it by this name. You can make an alias of it with any name you like.',
    [
      ['alias', 'Make an Alias'],
      ['', 'OK'],
    ],
  );
  if (answer === 'alias') makeAlias(ref);
}

export function initRename() {
  initAsk();
  registerActions({ 'app:rename': askAppName });
  const isOurs = (target) => target.closest?.('.batch-names');
  document.addEventListener('input', ({ target }) => isOurs(target) && draw());
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'batch-names' && !$('.primary', target).disabled)
      give(newNames(items, valuesOf(target)));
  });
}
