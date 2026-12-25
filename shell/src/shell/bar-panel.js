/**
 * One small panel of glass for everything that opens from a sign of the menu bar or from the dock.
 * Whoever opens it says what is in it, and draws it again when something changed.
 */
import { $, $$ } from '../core/dom.js';
import { isTurned, turnNow } from '../core/language.js';
import { patch } from '../core/patch.js';
import { togglePopover } from './overlays.js';

const FIELDS = 'button:enabled, input:enabled, select:enabled, a[href]';
/** { name, trigger, draw, onClose } of the one that is open. */
let now = null;
const panel = () => $('#bar-panel');

export const panelIsOpen = (name) =>
  now?.name === name && !panel().hidden && !panel().dataset.leaving;

/** Below the menu bar it keeps to the side of its sign. Above the dock it stands in the middle. */
function place() {
  const box = now.box;
  const { style, offsetWidth: width } = panel();
  const isBelow = box.top < innerHeight / 2;
  const middle = box.left + box.width / 2 - width / 2;
  const side = isTurned() ? box.left : box.right - width;
  const left = isBelow ? side : middle;
  style.left = `${Math.max(8, Math.min(left, innerWidth - width - 8))}px`;
  style.top = isBelow ? `${box.bottom + 7}px` : 'auto';
  style.bottom = isBelow ? 'auto' : `${innerHeight - box.top + 16}px`;
  panel().dataset.exit = isBelow ? 'translateY(-8px) scale(.97)' : 'translateY(8px) scale(.97)';
}

/** Returns whether it is open now. The same sign closes it again. */
export function openPanel(name, trigger, draw, { label, onClose } = {}) {
  const isAgain = panelIsOpen(name);
  // A sign that waited behind the arrow opens its panel in the same place.
  if (trigger.closest('#bar-panel') && now) trigger = now.trigger;
  const hadKeys = document.activeElement === trigger;
  const box = trigger.getBoundingClientRect();
  if (isAgain) {
    togglePopover('#bar-panel');
    return false;
  }
  if (panelIsOpen(now?.name)) togglePopover('#bar-panel');
  now?.onClose?.();
  now = { name, trigger, draw, box, onClose };
  togglePopover('#bar-panel', trigger);
  panel().className = `popover glass thick of-${name}`;
  panel().setAttribute('aria-label', label ?? name);
  panel().innerHTML = draw();
  panel().scrollTop = 0;
  turnNow();
  place();
  if (hadKeys) $(FIELDS, panel())?.focus();
  return true;
}

/** Draws it anew when it is open and shows this. A slider that is held stays in the hand. */
export function redrawPanel(name) {
  if (!panelIsOpen(name) || $('input[type=range]:active', panel())) return;
  patch(panel(), now.draw());
  turnNow();
  place();
}

/** The nearest one in the direction of the arrow key. */
function next(from, key) {
  const [x, y] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[
    key
  ];
  const middle = (element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    return [left + width / 2, top + height / 2];
  };
  const [fromX, fromY] = middle(from);
  const far = (element) => {
    const [toX, toY] = middle(element);
    const along = (toX - fromX) * x + (toY - fromY) * y;
    const across = Math.abs((toX - fromX) * y) + Math.abs((toY - fromY) * x);
    return along > 2 ? along + across * 2 : Infinity;
  };
  const best = $$(FIELDS, panel())
    .map((element) => [far(element), element])
    .sort((a, b) => a[0] - b[0])[0];
  return best && best[0] < Infinity ? best[1] : null;
}

function onKey(event) {
  const { target, key } = event;
  if (key === 'Escape') return now?.trigger.focus?.();
  if (!key.startsWith('Arrow') || event.ctrlKey || event.altKey || event.metaKey) return;
  // The arrow keys move a slider and choose in a list.
  const isUsed = target.matches('input[type=range]') && /Left|Right/.test(key);
  if (isUsed || target.matches('select, input:not([type=range], [type=checkbox])')) return;
  event.preventDefault();
  next(target, key)?.focus();
}

export function initBarPanel() {
  panel().addEventListener('keydown', onKey);
  new MutationObserver(() => {
    if (!now || (!panel().hidden && !panel().dataset.leaving)) return;
    const { onClose } = now;
    now = null;
    onClose?.();
  }).observe(panel(), { attributes: true, attributeFilter: ['hidden', 'data-leaving'] });
}
