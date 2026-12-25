/**
 * Back and forward in the window under the pointer: with two fingers that move sideways on the
 * touchpad, and with the buttons at the side of a mouse. They press the same buttons that the bar
 * of the window has (`way` in a tool group), so an app without them is left alone.
 */
import { $ } from '../core/dom.js';
import { isTurned } from '../core/language.js';
import { prefs } from '../core/prefs.js';
import { makePull, PAUSE, scrollsAside } from '../core/pull.js';
import { symbol } from '../art/icons.js';

const windowOf = (target) => target.closest?.('#windows > .window');
const isFree = (target) => !target.closest('#layer, .popover, #lock, #power');
const wayButton = (element, name) => $(`.bar [data-way="${name}"]:enabled`, element);
/** The page before lies on the left, and in a page from right to left on the right. */
const nameOf = (way) => (way < 0 === isTurned() ? 'forward' : 'back');

let element = null;
let arrow = null;
let timer;

function canPull(way, target) {
  element = windowOf(target);
  return Boolean(
    element &&
    isFree(target) &&
    wayButton(element, nameOf(way)) &&
    !scrollsAside(target, element, way),
  );
}
const pull = makePull(canPull);

function show({ way, part }) {
  if (!arrow) {
    arrow = document.createElement('div');
    arrow.className = 'way-arrow glass';
    arrow.dataset.way = nameOf(way);
    arrow.setAttribute('aria-hidden', 'true');
    arrow.innerHTML = symbol(nameOf(way), 2.4);
    element.append(arrow);
  }
  arrow.style.setProperty('--part', part);
}

function hide(isDone) {
  const old = arrow;
  arrow = null;
  if (!old) return;
  old.classList.add(isDone ? 'done' : 'gone');
  setTimeout(() => old.remove(), 260);
}

function end() {
  pull.end();
  hide(false);
}

/** A wheel that is pushed aside makes steps, and what it tells in the old way is no multiple. */
const isTouchpad = ({ deltaMode, deltaX, wheelDeltaX }) =>
  deltaMode === 0 && Math.abs(wheelDeltaX + 3 * deltaX) < 3;

function onWheel(event) {
  if (!prefs.swipeBack || event.ctrlKey || event.shiftKey) return;
  // Maps and pictures move by themselves.
  if (event.defaultPrevented || (event.deltaX && !isTouchpad(event))) return;
  clearTimeout(timer);
  timer = setTimeout(end, PAUSE);
  const found = pull.move(event.deltaX, event.deltaY, event.target);
  if (!found) return;
  show(found);
  if (!found.isDone) return;
  hide(true);
  wayButton(element, nameOf(found.way))?.click();
}

const SIDES = { 3: 'back', 4: 'forward' };

function onButton(event) {
  const name = SIDES[event.button];
  if (!name) return;
  // The browser around the page would leave it.
  event.preventDefault();
  const element = windowOf(event.target);
  if (event.type === 'mousedown' && element && isFree(event.target))
    wayButton(element, name)?.click();
}

export function initWays() {
  document.addEventListener('wheel', onWheel, { passive: true });
  for (const type of ['mousedown', 'mouseup', 'auxclick'])
    document.addEventListener(type, onButton);
}
