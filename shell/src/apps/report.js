/**
 * Report a Problem: shows the whole report before anything leaves the computer. The person can
 * change every word of it, and chooses what happens with it.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { letterFor, pageFor, REPORT_MAIL, textOf, titleOf, titleOfStop } from '../data/report.js';
import { createFile, nameOf } from '../data/text-files.js';
import { notify } from '../shell/notifications.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { ask } from './archive-dialogs.js';
import { chooseFolder } from './file-dialog.js';
import { composeTo } from './mail.js';

const APP = 'report';
/** `details` is null until the computer has answered. `round` makes new fields for a new report. */
const state = { program: '', time: 0, words: '', details: null, asked: false, round: 0 };

const SAMPLE = `Version: 0.1.0
Base: Debian GNU/Linux 13 (trixie), Linux 6.12
Computer: LENOVO ThinkPad X220
Processor: Intel(R) Core(TM) i5-2520M, 4 cores
Memory: 3.7 GB
Graphics: hardware
System: installed on the disk

Last messages:
\`\`\`
The desktop of number 1000 is shown
Reading [path]
No answer from [address]
\`\`\``;

async function load() {
  const { round } = state;
  state.asked = true;
  const answer = system
    ? await call('report.make', state.program, state.time).catch(({ message }) => ({
        text: `The computer could not add any information: ${message}`,
      }))
    : { text: SAMPLE };
  if (round !== state.round) return;
  state.details = answer.text;
  renderWindow(APP);
}

function start(program = '', time = 0) {
  Object.assign(state, { program, time, words: '', details: null, asked: false });
  state.round += 1;
}

const field = (name, label, text, more) =>
  `<label class="report-${name}"><b>${label}</b><textarea data-report="${name}" data-key="${name} ${state.round}" dir="auto" ${more}>\n${esc(text)}</textarea></label>`;

function render() {
  if (!state.asked) load();
  const { program, words, details } = state;
  const waits = details === null;
  const way = (action, label, isMain) =>
    `<button class="text-button ${isMain ? 'primary' : ''}" ${on(action)} ${waits ? 'disabled' : ''}>${label}</button>`;
  return {
    className: 'report',
    heading: '',
    body: `<h2>${program ? titleOfStop(program) : 'Report a Problem'}</h2>
      <p>This is the whole report. Nothing has been sent, and nothing is sent without your approval.</p>
      ${program ? '' : `<p class="report-first">Is the problem with sound or a microphone? <button class="text-button" ${on('settings:open', 'sound-check')}>Sound Check…</button></p>`}
      ${field('words', 'What happened?', words, 'rows="4" maxlength="4000" placeholder="What did you do, and what happened?"')}
      ${
        waits
          ? '<p class="empty" data-key="wait" role="status">Collecting information about the computer…</p>'
          : field('details', 'What the computer adds', details, 'spellcheck="false"')
      }
      <small>The computer has removed the names, files, networks, addresses and passwords that it found. Read the report before you send it. You can change or delete every word.</small>
      <footer>${way('report:copy', 'Copy')}${way('report:save', 'Save…')}<span class="grow"></span>${REPORT_MAIL ? way('report:mail', 'Send by Mail…') : ''}${way('report:page', 'Open on GitHub…', true)}</footer>`,
  };
}

const whole = () => textOf(state.words, state.details ?? '');
const title = () => titleOf(state.program, state.words);
const put = (text) => navigator.clipboard.writeText(text);
const tell = (heading, text) => notify(APP, heading, text);

async function openPage() {
  const { address, fits } = pageFor(title(), whole());
  const sure = await ask(
    'Send this report to GitHub?',
    fits
      ? 'The report goes to GitHub, and a page opens in the browser with the text filled in. When you send it there, everyone can read it and sees your name at GitHub. You need an account there.'
      : 'The report is long, so it was copied. Paste it into the page that opens in the browser. When you send it there, everyone can read it and sees your name at GitHub. You need an account there.',
    [
      ['', 'Cancel'],
      ['yes', 'Open GitHub'],
    ],
    '',
    APP,
  );
  if (!sure) return;
  try {
    if (!fits) await put(whole());
    if (system) await call('web.open', address);
    else window.open(address, '_blank', 'noopener');
  } catch ({ message }) {
    tell('The page did not open', message);
  }
}

async function save() {
  const text = `${title()}\n\n${whole()}\n`;
  const folder = await chooseFolder('Documents', 'Save Here');
  if (folder === null) return;
  try {
    const { path } = await createFile(folder, 'Problem report.txt', text);
    tell('The report was saved', `“${nameOf(path)}”`);
  } catch ({ message }) {
    tell('The report was not saved', message);
  }
}

export const report = {
  render,
  init() {
    registerActions({
      /** `value` is "program time" after a stop, or nothing. */
      'report:open'(value = '') {
        const [program = '', time = '0'] = value.split(' ');
        // What somebody has begun to write about the same thing stays.
        if (!state.words || program !== state.program || Number(time) !== state.time)
          start(program, Number(time));
        openWindow(APP);
        renderWindow(APP);
        $('[data-report="words"]')?.focus();
      },
      'report:copy': () =>
        put(whole()).then(
          () => tell('The report was copied', 'You can paste it where you want to send it.'),
          ({ message }) => tell('The report was not copied', message),
        ),
      'report:save': save,
      'report:page': openPage,
      'report:mail': () => composeTo(letterFor(REPORT_MAIL, title(), whole())),
    });
    document.addEventListener('input', ({ target }) => {
      const { report: name } = target.dataset ?? {};
      if (name) state[name] = target.value;
    });
  },
};
