/**
 * Windows of real apps belong to desktops, as those of the shell do. The compositor has desktops of
 * its own and shows one of them, with the shell on each. This keeps them in step with the row of
 * spaces: a full screen window of the shell has no desktop there, so the last one stays.
 *
 * While the row slides, pictures of the apps slide along. The real windows come back at its end.
 */
import { registerActions } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { call, system } from '../core/system.js';
import {
  allRealWindows,
  coverApps,
  onRealWindows,
  showDesk,
  showRealWindow,
} from './real-windows.js';
import { stride } from './scene.js';
import { addSpace, currentSpace, isDesktop, spaceIndex, spaces } from './spaces.js';
import { deleteSpace, slides, stepSpace, switchSpace } from './windows.js';

/** Pictures of the desktops that were left last. More would take too much memory. */
const KEPT = 3;
const pictures = new Map();
let shown = 1;
let passing = false;
let sliding = [];

const spaceOf = (desk) => spaces.find((space) => space.desk === desk);
/** Windows can be on a desktop that the row does not have, after the page was loaded again. */
const spaceFor = (desk) => spaceOf(desk) ?? (addSpace(null, desk) && spaceOf(desk));
const deskOf = (id) => spaces[spaceIndex(id)]?.desk ?? null;

const isUsed = (desk) => allRealWindows().some((win) => win.desk === desk && !win.minimized);

function keepPicture(desk, image) {
  pictures.delete(desk);
  if (image) pictures.set(desk, image);
  for (const old of [...pictures.keys()].slice(0, -KEPT)) pictures.delete(old);
}

function put(space, image) {
  if (!image || !space) return;
  image.id = '';
  image.className = 'desk-picture';
  image.hidden = false;
  $('#apps-picture').after(image);
  sliding.push({ image, space: space.id });
}

function draw(value) {
  for (const { image, space } of sliding)
    image.style.translate = `${(spaceIndex(space) - value) * stride()}px`;
}

function end() {
  if (!sliding.length && !document.body.classList.contains('desks-slide')) return;
  document.body.classList.remove('desks-slide');
  // The windows need a moment to be drawn above the page.
  const old = sliding.splice(0);
  setTimeout(() => old.forEach(({ image }) => image.remove()), 160);
}

async function change(next, go) {
  const last = shown;
  shown = next;
  document.body.classList.add('desks-slide');
  const picture = (await coverApps().catch(() => null))?.cloneNode();
  put(spaceOf(last), picture);
  keepPicture(last, picture?.cloneNode());
  await call('windows.desk', next).catch(() => {});
  showDesk(next);
  if (isUsed(next)) put(spaceOf(next), pictures.get(next));
  passing = true;
  go();
  passing = false;
}

/** The desktop beside another one. */
function neighbour(desk, step) {
  const desks = spaces.filter((space) => space.desk);
  return desks[desks.findIndex((space) => space.desk === desk) + step];
}

export const desktops = () => spaces.filter((space) => space.desk);
export const shownDesk = () => shown;

/** Moves the window of a real app to a desktop of the row. The user stays here. */
export const sendWindow = (id, space) => call('windows.send', id, deskOf(space));

export function moveBy(win, step) {
  const to = neighbour(win.desk, step) ?? (step > 0 && spaceOf(deskOf(addSpace())));
  return to ? sendWindow(win.id, to.id).then(() => to) : null;
}

export function initDesks() {
  registerActions({
    'desks:new': () => {
      const id = addSpace();
      if (id) switchSpace(id);
    },
    'desks:close': () => isDesktop(currentSpace()) && deleteSpace(currentSpace()),
    'desks:step': (step) => stepSpace(Number(step)),
  });
  if (!system) return;

  slides.draw = draw;
  slides.end = end;
  slides.hold = (space, go) => {
    const next = deskOf(space);
    if (passing || !next || next === shown) return false;
    change(next, go);
    return true;
  };
  slides.removed = (desk, heir) => {
    pictures.delete(desk);
    if (!desk || !heir) return;
    const stays = shown === desk ? heir : shown;
    const isEmpty = !allRealWindows().some((win) => win.desk === desk);
    shown = stays;
    const merged = isEmpty ? Promise.resolve() : call('windows.merge', desk, heir);
    merged
      .catch(() => {})
      .then(() => call('windows.desk', stays))
      .catch(() => {})
      .then(() => showDesk(stays));
  };

  // The compositor goes to the desktop of a window that is chosen, for example in the dock.
  onRealWindows(() => {
    allRealWindows().forEach((win) => win.desk && spaceFor(win.desk));
    const far = allRealWindows().find(
      (win) => win.active && !win.minimized && !win.top && win.desk !== shown,
    );
    const space = far && spaceOf(far.desk);
    if (!space || document.body.classList.contains('desks-slide')) return;
    shown = far.desk;
    showDesk(shown);
    passing = true;
    switchSpace(space.id, null);
    passing = false;
    showRealWindow(far.id);
  });
  call('windows.desk', shown).catch(() => {});
}
