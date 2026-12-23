import { onBeforeAction, registerActions } from '../core/actions.js';
import { $, $$, esc, isSmallScreen, on } from '../core/dom.js';
import { SpringValue, timings } from '../core/motion.js';
import { patch } from '../core/patch.js';
import { prefs, reducedMotion, setPref } from '../core/prefs.js';
import { folderIcon, symbol, trashIcon } from '../art/icons.js';
import { addLens } from '../art/refraction.js';
import { smallPicture } from '../apps/previews.js';
import { appName, iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { folders, refOf } from '../data/folders.js';
import { dockApps, systemApps } from '../data/system-apps.js';
import { item, line, submenu } from './menu.js';
import { closePopovers, togglePopover } from './overlays.js';
import { isMinimized, openApps } from './real-windows.js';
import { hasTabs } from './tabs.js';
import { getActive, isOut, openWindow, windows } from './windows.js';

/** Icon spacing as measured against the icon size. */
const CELL = 1.15;
const EDGE = 0.16;
const DIVIDER = 0.26;
const REACH = 3.1;
const GROWTH = 0.75;
/** Icons are drawn at their largest size, so growing never has to draw them again. */
const LARGEST = 1 + GROWTH;
/** These stay in the dock, as the way back to everything else. */
const FIXED = ['files', 'apps'];

let known = new Set();
let iconSize = 52;

/* ---------- Drawing ---------- */

/** Numbers on the icons, such as that of the unread messages. */
const badges = new Map();
export function setBadge(id, count) {
  if ((badges.get(id) ?? 0) === count) return;
  badges.set(id, count);
  renderDock();
}
const badge = (id) =>
  badges.get(id) ? `<em class="badge">${badges.get(id) > 999 ? '999+' : badges.get(id)}</em>` : '';

const appButton = (id) =>
  `<button ${on('dock:open', id)} data-key="${id}" class="${windows.has(id) || openApps().includes(id) ? 'running' : ''}" aria-label="${appName(id)}${badges.get(id) ? `, ${badges.get(id)} new` : ''}"><span class="art">${iconFor(id)}${badge(id)}</span></button>`;

/** A minimized window waits on the right side as a small picture of itself. */
const windowButton = ([id, win]) =>
  `<button ${on('window:open', id)} data-key="window-${id}" data-minimized="${id}" class="shelf ${win.leaving ? 'coming' : ''}" aria-label="${appName(id)}"><span class="art"><span class="paper"></span>${iconFor(id)}</span></button>`;

const pinnedApps = () => {
  const pinned = (prefs.dock ?? dockApps).filter(
    (id) => systemApps[id] || prefs.installed.includes(id),
  );
  if (prefs.mode === 'developer' && !pinned.includes('terminal')) pinned.push('terminal');
  return pinned;
};

let drawnHtml = '';
let drawnKeys = '';

export function renderDock() {
  if (dragging) return;
  const pinned = pinnedApps();
  const others = [...new Set([...prefs.installed, ...windows.keys(), ...openApps()])].filter(
    (id) => !pinned.includes(id) && !systemApps[id]?.hidden && (systemApps[id] || findApp(id)),
  );
  const shelf = prefs.minimizeToIcon
    ? []
    : [...windows].filter(([, win]) => win.minimized || win.leaving);
  const html = `${pinned.map(appButton).join('')}${others.length ? `<i data-key="line-apps"></i>${others.map(appButton).join('')}` : ''}<i data-key="line"></i>${shelf.map(windowButton).join('')}
    <button ${on('dock:stack')} data-key="downloads" aria-label="Downloads"><span class="art">${folderIcon('downloads')}</span></button>
    <button ${on('files:go', 'trash')} data-key="trash" aria-label="Trash"><span class="art">${trashIcon(folders.trash.items.length > 0)}</span></button>`;

  const count = pinned.length + others.length + shelf.length + 2;
  const room = (innerWidth - 70) / (count * CELL + 0.7);
  const size = isSmallScreen() ? 50 : Math.min(prefs.dockSize, room);
  const keys = [...html.matchAll(/data-key="([^"]+)"/g)].map(([, key]) => key).join();
  const moves = drawnKeys && keys !== drawnKeys && size === iconSize;
  const same = html === drawnHtml && size === iconSize;
  drawnHtml = html;
  drawnKeys = keys;
  iconSize = size;
  document.documentElement.style.setProperty('--dock-icon', `${iconSize}px`);
  document.body.classList.toggle('dock-hides', prefs.dockHide);

  const dock = $('#dock');
  const draw = () => patch(dock, html);
  if (moves) shiftIcons(draw);
  else if (!same || $('.taken', dock)) draw();
  for (const [id, { picture }] of shelf) if (picture) drawPicture(id, picture);
  const buttons = $$('button', dock);
  for (const button of buttons) {
    // The place of a minimizing window must have its full width when the genie aims at it.
    const isNew = known.size && !known.has(button.dataset.key) && !button.dataset.minimized;
    if (isNew) $('.art', button).animate([{ scale: 0.2, opacity: 0 }, {}], timings.panel);
  }
  known = new Set(buttons.map((button) => button.dataset.key));
  drawDock();
}

function drawPicture(id, picture) {
  const paper = $(`#dock [data-minimized="${id}"] .paper`);
  if (paper.picture === picture) return;
  paper.picture = picture;
  const canvas = document.createElement('canvas');
  canvas.dataset.extra = 'picture';
  const scale = 160 / Math.max(picture.width, picture.height);
  canvas.width = picture.width * scale;
  canvas.height = picture.height * scale;
  const context = canvas.getContext('2d');
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  paper.replaceChildren(canvas);
}

/* ---------- Magnification ---------- */

let pointerX = null;
let hovering = false;
let frame = 0;
const strength = new SpringValue(0, { duration: 0.24, bounce: 0 }, drawDock);

const zoomAt = (distance) =>
  1 + GROWTH * strength.value * Math.cos((Math.min(1, distance) * Math.PI) / 2) ** 2;

/** Left edges and widths of all dock items when the pointer is over point `focus` at rest. */
function dockLayout(items, focus) {
  let rest = EDGE;
  const cells = items.map((item) => {
    const width = item.tagName === 'I' ? DIVIDER : CELL;
    const start = rest;
    rest += width;
    const zoom = item.tagName === 'I' ? 1 : zoomAt(Math.abs(focus - start - width / 2) / REACH);
    return { start, width, zoom };
  });
  const total = rest + EDGE;
  const grown = 2 * EDGE + cells.reduce((sum, cell) => sum + cell.width * cell.zoom, 0);
  let left = EDGE - grown / 2;
  for (const cell of cells) {
    cell.left = left;
    left += cell.width * cell.zoom;
  }
  return { cells, total, grown };
}

/** Where a resting point ends up once the dock has grown around it. */
function grownPosition(items, focus) {
  const { cells } = dockLayout(items, focus);
  const cell = cells.findLast((other) => other.start <= focus) ?? cells[0];
  return cell.left + (focus - cell.start) * cell.zoom;
}

/**
 * Draws one frame of the dock. The icon under the pointer must stay under it while the dock
 * grows, so we search for the resting point that lands exactly on the pointer. Icons only get
 * a transform: nothing is measured or painted again, which keeps old computers smooth.
 */
function drawDock() {
  const dock = $('#dock');
  const glass = $('#dock-glass');
  const items = $$('#dock > :is(button, i)');
  const grows = pointerX !== null && strength.value > 0.002;
  dock.classList.toggle('zooming', grows);
  if (!grows) {
    for (const item of items) {
      item.style.transform = '';
      if (item.firstElementChild) item.firstElementChild.style.transform = '';
    }
    glass.style.inset = '';
    if (!hovering) pointerX = null;
  }
  if (pointerX === null) return showLabel(null);

  const goal = (pointerX - innerWidth / 2) / iconSize;
  let low = 0;
  let high = dockLayout(items, 0).total;
  for (let i = 0; i < 12; i++) {
    const middle = (low + high) / 2;
    if (grownPosition(items, middle) < goal) low = middle;
    else high = middle;
  }
  const { cells, total, grown } = dockLayout(items, low);
  const centers = cells.map((cell) => cell.left + (cell.width * cell.zoom) / 2);
  if (grows) {
    items.forEach((item, i) => {
      const { start, width, zoom } = cells[i];
      const shift = (centers[i] - (start + width / 2 - total / 2)) * iconSize;
      item.style.transform = `translateX(${shift.toFixed(2)}px)`;
      if (item.firstElementChild)
        item.firstElementChild.style.transform = `scale(${(zoom / LARGEST).toFixed(4)})`;
    });
    glass.style.inset = `0 ${(((total - grown) / 2) * iconSize).toFixed(1)}px`;
  }
  const at = cells.findIndex((c) => goal >= c.left && goal < c.left + c.width * c.zoom);
  const button = items[at];
  const free = $('#dock-menu').hidden && $('#stack').hidden && !dragging;
  if (!hovering || !free || !button?.matches('button')) return showLabel(null);
  showLabel(button.getAttribute('aria-label'), centers[at] * iconSize, cells[at].zoom * iconSize);
}

const drawSoon = () => {
  frame ||= requestAnimationFrame(() => {
    frame = 0;
    drawDock();
  });
};

/** The name above an icon. It rides along with the icon while the dock grows. */
function showLabel(text, x, height) {
  const label = $('#tooltip');
  label.hidden = !text;
  if (!text) return;
  if (label.textContent !== text) label.textContent = text;
  const bottom = innerHeight - labelBase + height + 11;
  label.style.transform = `translate(calc(${(innerWidth / 2 + x).toFixed(1)}px - 50%), ${-bottom.toFixed(1)}px)`;
}

let labelBase = 0;

function onMove(event) {
  if (event.pointerType === 'touch' || isSmallScreen() || dragging) return;
  if (!hovering) {
    hovering = true;
    labelBase = $('#dock').getBoundingClientRect().bottom - iconSize * 0.22;
  }
  pointerX = event.clientX;
  if (prefs.dockMagnify && !reducedMotion() && strength.target !== 1) strength.to(1);
  drawSoon();
}

function settle() {
  hovering = false;
  showLabel(null);
  strength.to(0);
}

/* ---------- Launching ---------- */

/** A launching app jumps like a ball. */
function bounce(id) {
  if (reducedMotion()) return;
  const up = 'cubic-bezier(.2,.6,.4,1)';
  const down = 'cubic-bezier(.6,0,.8,.4)';
  $(`#dock [data-action="dock:open"][data-value="${id}"] .icon`)?.animate(
    [
      { translate: '0 0', easing: up },
      { translate: '0 -52%', offset: 0.27, easing: down },
      { translate: '0 0', offset: 0.54, easing: up },
      { translate: '0 -30%', offset: 0.75, easing: down },
      { translate: '0 0' },
    ],
    { duration: 1080 },
  );
}

function openFromDock(id) {
  if (id === 'apps') return openLauncher();
  const isNew = !windows.has(id) && !openApps().includes(id);
  openWindow(id);
  if (isNew) bounce(id);
}

let openLauncher = () => {};
export const setLauncher = (launcher) => (openLauncher = launcher);

/* ---------- Downloads stack ---------- */

/** Opens a folder of the dock as a fan. */
function openStack(_value, button) {
  if (!togglePopover('#stack')) return;
  const stack = $('#stack');
  const items = [...folders.downloads.items].sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0));
  const shown = items.slice(0, 7);
  const box = button.getBoundingClientRect();
  stack.innerHTML =
    `<button ${on('files:go', 'downloads')} style="--i:${shown.length}"><span>Open in Files</span><b>${symbol('forward', 2.2)}</b></button>` +
    shown
      .map(
        (item, i) =>
          `<button ${on('files:open', refOf('downloads', item))} style="--i:${shown.length - 1 - i}"><span>${esc(item.name)}</span>${smallPicture(item)}</button>`,
      )
      .join('');
  stack.style.right = `${innerWidth - box.right + (box.width - 52) / 2}px`;
  stack.style.bottom = `${innerHeight - box.top + 6}px`;
  $('#tooltip').hidden = true;
}

/* ---------- Menu ---------- */

function showMenu(event) {
  const button = event.target.closest('#dock button');
  if (!button) return;
  event.preventDefault();
  const id = button.dataset.value;
  let items = '';
  if (button.dataset.action === 'dock:open') {
    const pinned = pinnedApps().includes(id);
    const win = windows.get(id) ?? (openApps().includes(id) ? { real: true } : undefined);
    if (win) items = item(appName(id), 'window:open', id, { checked: id === getActive() }) + line;
    if (hasTabs(id)) items += item('New Tab', 'tabs:new', id) + line;
    if (!FIXED.includes(id))
      items +=
        submenu(
          'Options',
          item('Keep in Dock', 'dock:pin', id, { checked: pinned }) +
            (prefs.installed.includes(id) ? item('Remove App…', 'uninstall:ask', id) : ''),
        ) + line;
    if (win)
      items +=
        (win.real ? '' : item('Show All Windows', 'mission-control:app', id)) +
        (win.away || (win.real && isMinimized(id))
          ? item('Show', 'window:open', id)
          : item('Hide', 'window:hide', id, { disabled: isOut(win) })) +
        (id === 'files' ? '' : item('Quit', 'window:close', id));
    else items += item('Open', 'dock:open', id);
    items += line;
  } else if (button.dataset.key === 'trash') {
    items = item('Open', 'files:go', 'trash');
    if (folders.trash.items.length) items += item('Empty Trash…', 'files:empty-ask');
    items += line;
  }
  closePopovers();
  togglePopover('#dock-menu');
  const menu = $('#dock-menu');
  menu.innerHTML =
    items +
    item(`Turn Hiding ${prefs.dockHide ? 'Off' : 'On'}`, 'dock:toggle-hide') +
    item(`Turn Magnification ${prefs.dockMagnify ? 'Off' : 'On'}`, 'dock:toggle-magnify') +
    line +
    item('Dock Settings…', 'settings:open', 'dock');
  const box = button.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(box.left + box.width / 2 - menu.offsetWidth / 2, innerWidth - menu.offsetWidth - 8))}px`;
  menu.style.bottom = `${innerHeight - box.top + 14}px`;
  $('#tooltip').hidden = true;
}

/** What can be done with an app where it is not open, such as in the list of all apps. */
export function appMenu(id) {
  const keep = FIXED.includes(id)
    ? ''
    : item('Keep in Dock', 'dock:pin', id, { checked: pinnedApps().includes(id) });
  const remove = prefs.installed.includes(id)
    ? line + item('Remove App…', 'uninstall:ask', id)
    : '';
  return item('Open', 'launch', id) + keep + remove;
}

function togglePin(id) {
  const pinned = pinnedApps();
  setPref('dock', pinned.includes(id) ? pinned.filter((other) => other !== id) : [...pinned, id]);
}

/* ---------- Drag to arrange or remove ---------- */

let dragging = false;
let swallowClick = false;

/** Moves the other icons to their new place with a spring. */
function shiftIcons(change) {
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

function startDrag(event) {
  const button = event.target.closest('#dock [data-action="dock:open"]');
  if (!button || event.button !== 0 || event.pointerType === 'touch') return;
  const id = button.dataset.value;
  const ghost = $('#dock-ghost');
  const dockTop = $('#dock').getBoundingClientRect().top;
  let removing = false;

  const begin = () => {
    dragging = true;
    settle();
    strength.stop(0);
    ghost.innerHTML = iconFor(id);
    ghost.style.width = `${iconSize}px`;
    ghost.hidden = false;
    button.classList.add('taken');
  };
  const move = (e) => {
    if (!dragging && Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 7) return;
    if (!dragging) begin();
    ghost.style.translate = `${e.clientX - iconSize / 2}px ${e.clientY - iconSize / 2}px`;
    removing = !FIXED.includes(id) && e.clientY < dockTop - iconSize * 1.5;
    ghost.classList.toggle('removing', removing);
    if (button.classList.contains('out') !== removing)
      shiftIcons(() => button.classList.toggle('out', removing));
    if (removing) return;
    const apps = $$('#dock [data-action="dock:open"]').filter((other) => other !== button);
    const next = apps.find((other) => {
      const box = other.getBoundingClientRect();
      return e.clientX < box.left + box.width / 2;
    });
    const place = next ?? $('#dock > i:last-of-type');
    if (place !== button.nextElementSibling) shiftIcons(() => place.before(button));
  };
  const end = () => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    if (!dragging) return;
    swallowClick = true;
    setTimeout(() => (swallowClick = false));
    const divider = $('#dock > i');
    const order = $$('#dock [data-action="dock:open"]')
      .filter((other) => divider.compareDocumentPosition(other) & Node.DOCUMENT_POSITION_PRECEDING)
      .map((other) => other.dataset.value);
    const target = button.getBoundingClientRect();
    const finish = () => {
      ghost.hidden = true;
      ghost.classList.remove('removing');
      dragging = false;
      setPref('dock', removing ? pinnedApps().filter((other) => other !== id) : order);
    };
    const effect = removing
      ? [{ scale: 1.4, opacity: 0, filter: 'blur(8px)' }]
      : [{ translate: `${target.left + (target.width - iconSize) / 2}px ${target.top}px` }];
    if (reducedMotion()) return finish();
    ghost
      .animate(effect, { duration: removing ? 220 : 180, easing: 'ease-out' })
      .finished.finally(finish);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

export function initDock() {
  const dock = $('#dock');
  const whole = $('#dock-float');
  addLens($('#dock-glass'));
  whole.addEventListener('pointermove', onMove);
  whole.addEventListener('pointerleave', settle);
  dock.addEventListener('pointerdown', startDrag);
  dock.addEventListener('contextmenu', showMenu);
  dock.addEventListener(
    'click',
    (event) => {
      if (swallowClick) event.stopPropagation();
    },
    true,
  );
  addEventListener('resize', renderDock);
  onBeforeAction((event) => {
    if (event.target.closest('#dock')) $('#tooltip').hidden = true;
  });
  registerActions({
    'dock:open': openFromDock,
    'dock:stack': openStack,
    'dock:pin': togglePin,
    'dock:toggle-hide': () => setPref('dockHide', !prefs.dockHide),
    'dock:toggle-magnify': () => setPref('dockMagnify', !prefs.dockMagnify),
  });
}
