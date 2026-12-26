/** Opening programs for Linux that came as one file (AppImage). The first time there is a question. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { dateText } from '../core/region.js';
import { call } from '../core/system.js';
import { notify } from '../shell/notifications.js';
import { closeLayer } from '../shell/overlays.js';
import { dialog, fail } from './installer.js';
import { askAboutProgram } from './unknown-programs.js';

const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
/** The file that the question on the screen is about: { path, state }. */
let asked = null;

async function start(path, state = null) {
  try {
    await call('programs.start', path, state);
  } catch ({ message }) {
    fail('', `${esc(nameOf(path))} did not open`, message);
  }
}

async function open(path) {
  try {
    const { asks, state, from, since } = await call('programs.look', path);
    if (!asks) return start(path);
    const day = dateText(new Date(since ?? Date.now()), {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
    });
    const text = await askAboutProgram(path, { from, day });
    asked = { path, state };
    dialog(
      '',
      `Open ${esc(nameOf(path))}?`,
      text,
      `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('programs:start')}>Open</button>`,
    );
  } catch ({ message }) {
    notify('files', nameOf(path), message);
  }
}

export function initLinuxPrograms() {
  registerActions({
    'programs:open': open,
    'programs:start': () => {
      closeLayer();
      if (asked) start(asked.path, asked.state);
      asked = null;
    },
  });
}
