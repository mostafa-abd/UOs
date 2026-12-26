/** "Does this computer fit?" for the installer and for System Settings. */
import { inRow } from '../core/language.js';
import { registerActions } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { sampleFit, verdicts } from '../data/fit.js';
import { formatBytes } from '../data/home-files.js';
import { renderWindow } from '../shell/windows.js';
import { LOOKING, button, group, intro, problem } from './settings-rows.js';

let found = system ? null : sampleFit;
let error = '';
const draw = () => ['settings', 'setup'].forEach(renderWindow);

export async function loadFit() {
  if (!system) return;
  try {
    found = await call('computer.fit');
    error = '';
  } catch ({ message }) {
    error = message;
  }
  draw();
}

/** What the part is called, or how large it is. */
function nameOf(id, { names, facts }) {
  const sizes = { memory: facts.memory * 1024 ** 2, disk: facts.disk };
  return inRow([names[id], sizes[id] ? formatBytes(sizes[id]) : ''].filter(Boolean));
}

function partRow({ id, name, state, text }) {
  const [word, tone] = verdicts[state];
  const detail = [esc(nameOf(id, found)), esc(text)].filter(Boolean);
  return `<div class="setting part"><span>${esc(name)}<small>${detail.join('<br>')}</small></span><span class="setting-buttons"><b class="state ${tone}">${word}</b></span></div>`;
}

/** The title and the text of the answer, and a row for each part. */
export const fitAnswer = () => ({
  title: found?.title ?? 'Is This Computer Compatible?',
  text: found?.text ?? '',
  html:
    problem(error) +
    `<div class="group parts">${found ? found.parts.map(partRow).join('') : error ? '' : LOOKING}</div>`,
});

export function fitPane() {
  const { title, text, html } = fitAnswer();
  return (
    intro('fit', 'What Universal OS requires, and what this computer has.') +
    group(
      `<div class="setting"><span>${esc(title)}<small>${esc(text)}</small></span>${button('fit:look', '', 'Search Again')}</div>`,
    ) +
    html +
    `<p class="setting-note">Nothing about this computer is sent anywhere.</p>`
  );
}

export const initFitPane = () => registerActions({ 'fit:look': loadFit });
