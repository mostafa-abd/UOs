/** A click on the name of a desktop in Mission Control changes it. */
import { registerActions } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { nameSpace, spaces, spaceName } from './spaces.js';

function edit(id, redraw) {
  const button = $(`#spaces-bar [data-name="${Number(id)}"]`);
  const space = spaces.find((other) => other.id === Number(id));
  if (!button || !space) return;
  const input = document.createElement('input');
  Object.assign(input, {
    className: 'rename',
    value: spaceName(space),
    maxLength: 30,
    dir: 'auto',
  });
  input.setAttribute('aria-label', 'Name of the desktop');
  let done = false;
  const end = (isKept) => {
    if (done) return;
    done = true;
    // The usual name is not kept, because it counts along when a desktop before it goes away.
    if (isKept && input.value.trim() !== spaceName(space)) nameSpace(space.id, input.value);
    redraw();
  };
  input.addEventListener('blur', () => end(true));
  input.addEventListener('keydown', (event) => {
    event.stopPropagation();
    if (event.key === 'Enter' || event.key === 'Escape') end(event.key === 'Enter');
  });
  button.replaceWith(input);
  input.focus();
  input.select();
}

export const initSpaceNames = (redraw) =>
  registerActions({ 'space:name': (id) => edit(id, redraw) });
