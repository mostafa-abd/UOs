/**
 * Small pictures of open windows, for the preview over the dock and for the app switcher. A window
 * of the shell is copied and drawn small. Of a real app there is only the last picture from full
 * screen, as the compositor gives none of single windows. The others are a card with their icon.
 */
import { $, $$, esc } from '../core/dom.js';
import { copyOf } from '../core/snapshot.js';
import { symbol } from '../art/icons.js';
import { appName, iconFor } from '../data/apps.js';
import { isAppLocked } from '../data/app-locks.js';
import { pictureOf } from './real-full.js';
import { allRealWindows } from './real-windows.js';
import { windows, windowsOf } from './windows.js';

/** The windows of an app: { id, key, title, real }. `id` is a number for those of real apps. */
export function picturesOf(app) {
  // In a fixed order, so that none moves when another one is used.
  const own = windowsOf(app)
    .toSorted()
    .map((id) => ({ id, key: app, title: titleOf(id) }));
  const real = allRealWindows()
    .filter(({ key }) => key === app)
    .map(({ id, program, title }) => ({ id, key: program, title, real: true }));
  return [...own, ...real].map((one) =>
    isAppLocked(app) ? { ...one, title: appName(app), locked: true } : one,
  );
}

/** What the window itself shows as its title, such as the folder in Files. */
const titleOf = (id) => $('.title b', windows.get(id).element)?.textContent.trim() || appName(id);

/** The place of a picture. `fillPictures` puts it there, only when it can be seen. */
export const pictureFrame = ({ id, key, locked, real }) =>
  `<span class="window-picture" data-picture="${esc(id)}" ${real ? 'data-real' : ''} ${locked ? 'data-locked' : ''}>${iconFor(key)}${locked ? `<em>${symbol('lock', 2.2)}</em>` : ''}</span>`;

function copyOfWindow(id, frame) {
  const win = windows.get(id);
  if (!win) return null;
  const { width, height } = win.element.style;
  const wide = width.endsWith('px') ? parseFloat(width) : innerWidth;
  const tall = parseFloat(height) || innerHeight;
  const scale = Math.min(frame.clientWidth / wide, frame.clientHeight / tall);
  const copy = copyOf(win.element);
  // Whoever looks for the window must not find its picture.
  delete copy.dataset.window;
  copy.hidden = false;
  copy.style.cssText = `left:0;top:0;width:${wide}px;height:${tall}px`;
  const stage = document.createElement('span');
  stage.className = 'window-copy';
  stage.style.cssText = `width:${wide}px;height:${tall}px;scale:${scale};left:${(frame.clientWidth - wide * scale) / 2}px;top:${(frame.clientHeight - tall * scale) / 2}px`;
  stage.append(copy);
  return stage;
}

/** Makes the pictures in this part of the page. They are gone with it. */
export function fillPictures(root) {
  for (const frame of $$('.window-picture:not([data-locked])', root)) {
    const { picture: id } = frame.dataset;
    const picture = 'real' in frame.dataset ? pictureOf(Number(id)) : copyOfWindow(id, frame);
    $('.window-copy, canvas', frame)?.remove();
    frame.classList.toggle('drawn', Boolean(picture));
    if (!picture) continue;
    picture.dataset.extra = 'picture';
    frame.prepend(picture);
  }
}
