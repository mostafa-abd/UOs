/** Parts of a window that fold up. They stay as the user left them when the window is drawn again. */
import { esc } from '../core/dom.js';

const folded = new Map();
const listeners = new Map();

export const isOpen = (name, open = true) => folded.get(name) ?? open;

/** `open` is how the part is before anybody touched it. */
export const foldout = (name, body, open = true) =>
  `<details data-fold="${esc(name)}" ${isOpen(name, open) ? 'open' : ''}><summary>${esc(name)}</summary>${body}</details>`;

/** Hears when somebody opens a part. */
export const onUnfold = (name, listener) => listeners.set(name, listener);

export const initFoldouts = () =>
  document.addEventListener(
    'toggle',
    ({ target }) => {
      const name = target.dataset?.fold;
      if (!name || folded.get(name) === target.open) return;
      const before = isOpen(name, !target.open);
      folded.set(name, target.open);
      if (target.open && !before) listeners.get(name)?.();
    },
    true,
  );
