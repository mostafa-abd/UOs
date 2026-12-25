/**
 * Dragging in the dock. Its own icons find another place or leave it, and apps and files from
 * elsewhere come in where the others make room. Apps are on the left side, files on the right.
 */
import { $, $$ } from '../core/dom.js';
import { timings } from '../core/motion.js';
import { reducedMotion } from '../core/prefs.js';
import { FIXED } from '../data/dock-items.js';

const SIDES = {
  apps: { icons: '#dock [data-action="dock:open"]', end: '#dock > i' },
  files: { icons: '#dock [data-action="dock:file"]', end: '#dock > [data-key="trash"]' },
};

/** Set by the dock: `size`, `calm`, `draw`, `picture`, `put(side, values)`, `folderAt` and `addApp`. */
let hooks = {};
let held = false;
let swallowClick = false;

/** While something is dragged, the dock is not drawn again. */
export const dockIsHeld = () => held;

/** Moves the other icons to their new place with a spring. */
export function shiftIcons(change) {
  const buttons = $$('#dock button');
  const before = new Map(buttons.map((button) => [button, button.getBoundingClientRect().left]));
  const glass = $('#dock-glass');
  const { width } = glass.getBoundingClientRect();
  change();
  if (reducedMotion()) return;
  const grown = (glass.getBoundingClientRect().width - width) / 2;
  if (Math.abs(grown) > 1)
    glass.animate([{ inset: `0 ${grown}px` }, { inset: '0' }], timings.panel);
  for (const [button, left] of before) {
    const dx = left - button.getBoundingClientRect().left;
    if (Math.abs(dx) > 1)
      button.animate([{ translate: `${dx}px 0` }, { translate: '0 0' }], timings.panel);
  }
}

/**
 * Moves what was dragged to its place and then does the work. No frames are drawn while a window
 * hides the page, so the work does not wait for the animation longer than it should take.
 */
export function flyTo(ghost, effect, duration, work) {
  if (reducedMotion()) return work();
  const animation = ghost.animate([effect], { duration, easing: 'ease-out', fill: 'forwards' });
  const late = new Promise((done) => setTimeout(done, duration + 60));
  Promise.race([animation.finished, late]).then(() => {
    work();
    animation.cancel();
  });
}

/** What an icon at this point goes in front of. `moved` is the icon itself. */
function spotAt(x, icons, end, moved) {
  const next = $$(icons).find((other) => {
    if (other === moved) return false;
    const { left, width } = other.getBoundingClientRect();
    return x < left + width / 2;
  });
  const last = $$(end).at(-1);
  // An icon on the other side of the line is no place for it.
  return next && next.compareDocumentPosition(last) & Node.DOCUMENT_POSITION_FOLLOWING
    ? next
    : last;
}

function moveTo(spot, button) {
  if (spot !== button.nextElementSibling) shiftIcons(() => spot.before(button));
}

/** The values of one side in the order in which they are seen now. */
function orderOf(side) {
  const { icons } = SIDES[side];
  const line = $('#dock > i');
  const isPinned = (button) =>
    side === 'files' || line.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_PRECEDING;
  return $$(icons)
    .filter(isPinned)
    .map((button) => button.dataset.value);
}

/* ---------- From elsewhere into the dock ---------- */

/** The room that the others make: { side, button, isNew }. */
let gap = null;

/** Makes room for something at this point. Returns false when the point is not over the dock. */
export function aimAtDock(x, y, side, value) {
  const glass = $('#dock-glass').getBoundingClientRect();
  const size = hooks.size();
  const isOver =
    glass.width > 0 &&
    y > glass.top - size * 0.4 &&
    x > glass.left - size &&
    x < glass.right + size;
  if (!isOver) return leaveDock();
  if (!gap) {
    held = true;
    hooks.calm();
    const old = $$(SIDES[side].icons).find((button) => button.dataset.value === value);
    const button = old ?? document.createElement('button');
    if (old) old.classList.add('taken');
    else Object.assign(button, { className: 'gap', tabIndex: -1, ariaHidden: 'true' });
    gap = { side, button, isNew: !old };
  }
  const { icons, end } = SIDES[side];
  // An app comes in front of the first line, behind which only running apps are, or of the arrow.
  const spot =
    side === 'apps'
      ? spotBefore($('#dock > :is(i, [data-key="rest"])'), x, gap.button)
      : spotAt(x, icons, end, gap.button);
  moveTo(spot, gap.button);
  return true;
}

const spotBefore = (line, x, moved) => {
  const spot = spotAt(x, SIDES.apps.icons, '#dock > i', moved);
  return line.compareDocumentPosition(spot) & Node.DOCUMENT_POSITION_FOLLOWING ? line : spot;
};

/** Where the icon will be, so that what is dragged can fly there. */
export const gapBox = () => gap?.button.getBoundingClientRect();

/** The icons close the room again. */
export function leaveDock() {
  if (!gap) return false;
  const { button, isNew } = gap;
  gap = null;
  held = false;
  if (isNew) shiftIcons(() => button.remove());
  else button.classList.remove('taken');
  hooks.draw();
  return false;
}

/** Keeps the values where the room is: ids of apps, or paths of files. */
export function dropInDock(values) {
  const { side, button } = gap;
  button.dataset.action = side === 'apps' ? 'dock:open' : 'dock:file';
  button.dataset.value = '';
  const order = orderOf(side).flatMap((value) =>
    value === '' ? values : values.includes(value) ? [] : [value],
  );
  button.dataset.key = `${side === 'apps' ? '' : 'file-'}${values[0]}`;
  button.classList.remove('gap');
  gap = null;
  held = false;
  hooks.put(side, order);
}

/* ---------- The icons of the dock itself ---------- */

function start(event) {
  const button = event.target.closest(`:is(${SIDES.apps.icons}, ${SIDES.files.icons})`);
  if (!button || event.button !== 0 || event.pointerType === 'touch') return;
  const id = button.dataset.value;
  const side = button.dataset.action === 'dock:open' ? 'apps' : 'files';
  const isFixed = side === 'apps' && FIXED.includes(id);
  const ghost = $('#dock-ghost');
  const size = hooks.size();
  const dockTop = $('#dock').getBoundingClientRect().top;
  let removing = false;
  let folder = null;

  const begin = () => {
    held = true;
    hooks.calm();
    ghost.innerHTML = hooks.picture(side, id);
    ghost.style.width = `${size}px`;
    ghost.hidden = false;
    button.classList.add('taken');
  };
  /** Over a folder in Files the app is put into it, and the dock keeps it. */
  const aim = (next) => {
    folder?.node?.classList.remove('drop-target');
    folder = next;
    folder?.node?.classList.add('drop-target');
    ghost.classList.toggle('adding', Boolean(folder));
  };
  const move = (e) => {
    if (!held && Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 7) return;
    if (!held) begin();
    ghost.style.translate = `${e.clientX - size / 2}px ${e.clientY - size / 2}px`;
    const isOut = e.clientY < dockTop - size * 1.5;
    aim(isOut && side === 'apps' ? hooks.folderAt(e) : null);
    removing = isOut && !isFixed && !folder;
    ghost.classList.toggle('removing', removing);
    if (button.classList.contains('out') !== removing)
      shiftIcons(() => button.classList.toggle('out', removing));
    if (isOut) return;
    const { icons, end } = SIDES[side];
    moveTo(spotAt(e.clientX, icons, end, button), button);
  };
  const end = (e) => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    if (!held) return;
    swallowClick = true;
    setTimeout(() => (swallowClick = false));
    const place = e.type === 'pointerup' && folder?.place;
    aim(null);
    const order = orderOf(side).filter((other) => !removing || other !== id);
    const target = button.getBoundingClientRect();
    const finish = () => {
      ghost.hidden = true;
      ghost.classList.remove('removing');
      button.classList.remove('taken');
      held = false;
      if (place) {
        hooks.draw();
        hooks.addApp(id, place, e);
      } else hooks.put(side, order);
    };
    const effect =
      removing || place
        ? { scale: place ? 0.6 : 1.4, opacity: 0, filter: place ? 'none' : 'blur(8px)' }
        : { translate: `${target.left + (target.width - size) / 2}px ${target.top}px` };
    flyTo(ghost, effect, removing ? 220 : 180, finish);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

export function initDockDrag(given) {
  hooks = given;
  const dock = $('#dock');
  dock.addEventListener('pointerdown', start);
  // The browser would drag the picture itself.
  dock.addEventListener('dragstart', (event) => event.preventDefault());
  dock.addEventListener(
    'click',
    (event) => {
      if (swallowClick) event.stopPropagation();
    },
    true,
  );
}
