import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { timings } from '../core/motion.js';
import { reducedMotion } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import {
  findItem,
  folders,
  isLoaded,
  onFoldersChange,
  placeOf,
  refOf,
  refreshFolders,
} from '../data/folders.js';
import { largePreview } from './previews.js';

/** Quick Look: a preview that grows out of the file and returns into it. */
let current = null;
let onMove = () => {};

export const quickLookIsOpen = () => current !== null;
export const onQuickLookMove = (listener) => (onMove = listener);

const openers = { picture: 'Photos', audio: 'Music', text: 'Text Editor', folder: 'Files' };

/** Samples have a stand-in installer. A real Windows program cannot be opened yet. */
function openerOf({ kind, path }) {
  if (kind === 'installer') return path ? null : 'Installer';
  return openers[kind] ?? (path ? 'an app' : null);
}

function render() {
  const item = findItem(current);
  const panel = $('#quick-look');
  const opener = openerOf(item);
  panel.className = `glass thick ${item.kind}${item.kind === 'text' || item.text || item.table ? ' paper' : ''}${panel.classList.contains('wide') ? ' wide' : ''}`;
  panel.innerHTML = `<header><button ${on('look:close')} aria-label="Close">${symbol('close', 2.4)}</button><button ${on('look:wide')} aria-label="Full screen">${symbol('max', 2.2)}</button><b>${esc(item.name)}</b>${opener ? `<button class="text-button" ${on('look:open')}>Open with ${opener}</button>` : ''}</header><div>${largePreview(item)}</div>`;
  const { kind, target } = item;
  if (kind === 'folder' && target && !isLoaded(target)) refreshFolders(target);
}

/** Only what arrives later is drawn again. A film goes on playing. */
function update() {
  if (!current) return;
  const item = findItem(current);
  if (!item) return closeQuickLook();
  if (['text', 'folder'].includes(item.kind)) render();
}

function flight() {
  const source = document.querySelector(`[data-ref="${current}"] :is(.icon, img)`);
  const panel = $('#quick-look').getBoundingClientRect();
  const from = source?.getBoundingClientRect();
  if (!from?.width) return { transform: 'scale(.6)', opacity: 0 };
  const x = from.left + from.width / 2 - panel.left - panel.width / 2;
  const y = from.top + from.height / 2 - panel.top - panel.height / 2;
  return { transform: `translate(${x}px,${y}px) scale(${from.width / panel.width})`, opacity: 0 };
}

export function openQuickLook(ref) {
  if (!findItem(ref)) return;
  const panel = $('#quick-look');
  panel.getAnimations().forEach((animation) => animation.cancel());
  current = ref;
  panel.classList.remove('wide');
  render();
  panel.hidden = false;
  if (reducedMotion()) return;
  panel.animate([flight(), { opacity: 1, offset: 0.16 }, { transform: 'none' }], timings.glide);
}

export function closeQuickLook() {
  if (!current) return;
  const panel = $('#quick-look');
  const to = flight();
  current = null;
  panel.querySelectorAll('audio, video').forEach((player) => player.pause());
  if (reducedMotion()) return void (panel.hidden = true);
  panel
    .animate([{ transform: 'none', opacity: 1 }, { opacity: 1, offset: 0.6 }, to], {
      duration: 240,
      easing: 'cubic-bezier(.4,0,.2,1)',
    })
    .finished.then(
      () => current ?? (panel.hidden = true),
      () => {},
    );
}

/** Shows the file before or after this one, of those that are chosen or of the whole folder. */
export function stepQuickLook(step, chosen) {
  const place = placeOf(current);
  const all = folders[place].items.map((item) => refOf(place, item));
  const refs = chosen.length > 1 ? all.filter((ref) => chosen.includes(ref)) : all;
  const next = refs[refs.indexOf(current) + step];
  if (!next) return;
  current = next;
  render();
  onMove(current);
}

export function initQuickLook() {
  onFoldersChange(update);
  registerActions({
    'look:close': closeQuickLook,
    'look:wide': () => $('#quick-look').classList.toggle('wide'),
    'look:open': () => {
      const ref = current;
      closeQuickLook();
      runAction('files:open', ref);
    },
  });
}
