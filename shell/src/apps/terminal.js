import { $, esc } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { appName } from '../data/apps.js';
import { modes } from '../data/catalog.js';
import { folders } from '../data/folders.js';
import { renderWindow } from '../shell/windows.js';

const PROMPT = 'demo@universal ~ %';
let lines = ['Demo terminal. Type help to see the commands.'];

const commands = {
  help: () => `Commands: ${Object.keys(commands).join('  ')}`,
  ls: () => folders.home.items.map((item) => item.name).join('   '),
  apps: () => prefs.installed.map(appName).join('   ') || 'No extra apps are installed',
  mode: () => modes[prefs.mode].name,
  memory: () => `Demo computer: ${prefs.memory} GB`,
  date: () => new Date().toString(),
  clear: () => ((lines = []), null),
};

export const terminal = {
  render: () => ({
    className: 'terminal',
    title: 'demo — shell — 80×24',
    body: `<pre>${lines.map(esc).join('\n')}</pre><form data-form="terminal"><label for="terminal-input">${PROMPT}</label><input id="terminal-input" aria-label="Command" autocomplete="off" autocapitalize="off" spellcheck="false"></form>`,
  }),
  submit(form) {
    const command = $('input', form).value.trim();
    lines.push(`${PROMPT} ${command}`);
    if (command) {
      const output = Object.hasOwn(commands, command)
        ? commands[command]()
        : `${command}: command not found`;
      if (output) lines.push(output);
    }
    renderWindow('terminal');
    const input = $('#terminal-input');
    input.focus();
    input.scrollIntoView({ block: 'nearest' });
  },
};
