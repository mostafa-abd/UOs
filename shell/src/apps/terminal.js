import { registerActions } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { appName } from '../data/apps.js';
import { modes } from '../data/catalog.js';
import { lookStyle } from '../data/font-look.js';
import { folders } from '../data/folders.js';
import { item } from '../shell/menu.js';
import { useTabs } from '../shell/tabs.js';
import { renderWindow } from '../shell/windows.js';

const PROMPT = 'demo@universal ~ %';
const fresh = () => ({ lines: ['Demo terminal. Type help to see the commands.'], last: '' });
const state = fresh();

const commands = {
  help: () => `Commands: ${Object.keys(commands).join('  ')}`,
  ls: () => folders.home.items.map((item) => item.name).join('   '),
  apps: () => prefs.installed.map(appName).join('   ') || 'No extra apps are installed',
  mode: () => modes[prefs.mode].name,
  memory: () => `Demo computer: ${prefs.memory} GB`,
  date: () => new Date().toString(),
  clear: () => ((state.lines = []), null),
};

const letters = () =>
  `${lookStyle(prefs.terminalLook)};font-size:${prefs.terminalLook.size ?? 12}px`;
const focusInput = () => $('[data-window="terminal"] #terminal-input')?.focus();

export const terminal = {
  init() {
    useTabs('terminal', {
      state,
      fresh,
      title: ({ last }) => `demo — ${last || 'shell'}`,
      ready: focusInput,
    });
    registerActions({
      'terminal:clear': () => {
        state.lines = [];
        renderWindow('terminal');
        focusInput();
      },
    });
  },
  menus: () => ({
    fileName: 'Shell',
    File:
      item('New Tab', 'tabs:new', 'terminal', { keys: '⌘T' }) +
      item('Clear', 'terminal:clear', '', { keys: '⌘K' }),
    beforeView: { Format: item('Fonts…', 'font:open', 'terminal', { icon: 'letters' }) },
  }),
  render: () => ({
    className: 'terminal',
    title: 'demo — shell — 80×24',
    body: `<div class="terminal-text" style="${esc(letters())}"><pre>${state.lines.map(esc).join('\n')}</pre><form data-form="terminal"><label for="terminal-input">${PROMPT}</label><input id="terminal-input" aria-label="Command" autocomplete="off" autocapitalize="off" spellcheck="false"></form></div>`,
  }),
  submit(form) {
    const command = $('input', form).value.trim();
    state.lines.push(`${PROMPT} ${command}`);
    if (command) state.last = command.split(' ')[0];
    if (command) {
      const output = Object.hasOwn(commands, command)
        ? commands[command]()
        : `${command}: command not found`;
      if (output) state.lines.push(output);
    }
    renderWindow('terminal');
    const input = $('#terminal-input');
    input.focus();
    input.scrollIntoView({ block: 'nearest' });
  },
};
