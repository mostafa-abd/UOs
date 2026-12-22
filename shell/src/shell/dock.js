import { onBeforeAction, registerActions } from '../core/actions.js';
import { $, $$, esc, isSmallScreen, on } from '../core/dom.js';
import { SpringValue, timings } from '../core/motion.js';
import { prefs, reducedMotion, setPref } from '../core/prefs.js';
import { folderIcon, symbol, trashIcon } from '../art/icons.js';
import { addLens } from '../art/refraction.js';
import { smallPicture } from '../apps/previews.js';
import { appName, iconFor } from '../data/apps.js';
import { folders, refOf } from '../data/folders.js';
import { dockApps, systemApps } from '../data/system-apps.js';
import { closePopovers, togglePopover } from './overlays.js';
import { openWindow, windows } from './windows.js';

/** Icon spacing as measured against the icon size. */
const CELL = 1.15;
const EDGE = 0.16;
const DIVIDER = 0.26;
const REACH = 3.1;
const GROWTH = 0.75;
/** These stay in the dock, as the way back to everything else. */
const FIXED = ['files', 'apps'];

let known = new Set();
let iconSize = 52;

/* ---------- Drawing ---------- */

const appButton = (id) =>
  `<button ${on('dock:open', id)} data-key="${id}" class="${windows.has(id) ? 'running' : ''}" aria-label="${appName(id)}">${iconFor(id)}</button>`;

/** A minimized window waits on the right side as a small picture of itself. */
const windowButton = ([id, win]) =>
  `<button ${on('window:open', id)} data-key="window-${id}" data-minimized="${id}" class="shelf ${win.leaving ? 'coming' : ''}" aria-label="${appName(id)}"><span></span>${iconFor(id)}</button>`;

const pinnedApps = () => {
  const pinned = (prefs.dock ?? dockApps).filter(
    (id) => systemApps[id] || prefs.installed.includes(id),
  );
  if (prefs.mode === 'developer' && !pinned.includes('terminal')) pinned.push('terminal');
  return pinned;
};

export function renderDock() {
  if (dragging) return;
  const pinned = pinnedApps();
  const others = [...new Set([...prefs.installed, ...windows.keys()])].filter(
    (id) => !pinned.includes(id) && !systemApps[id]?.hidden,
  );
  const shelf = prefs.minimizeToIcon
    ? []
    : [...windows].filter(([, win]) => win.minimized || win.leaving);
  const dock = $('#dock');
  dock.innerHTML = `${pinned.map(appButton).join('')}${others.length ? `<i></i>${others.map(appButton).join('')}` : ''}<i></i>${shelf.map(windowButton).join('')}
    <button ${on('dock:stack')} data-key="downloads" aria-label="Downloads">${folderIcon('downloads')}</button>
    <button ${on('files:go', 'trash')} data-key="trash" aria-label="Trash">${trashIcon(folders.trash.items.length > 0)}</button>`;

  for (const [id, { picture }] of shelf) if (picture) drawPicture(id, picture);

  const buttons = $$('button', dock);
  const room = (innerWidth - 70) / (buttons.length * CELL + 0.7);
  iconSize = isSmallScreen() ? 50 : Math.min(prefs.dockSize, room);
  document.documentElement.style.setProperty('--dock-icon', `${iconSize}px`);
  document.body.classList.toggle('dock-hides', prefs.dockHide);

  const keys = buttons.map((button) => button.dataset.key);
  for (const button of buttons) {
    // The place of a minimizing window must have its full width when the genie aims at it.
    const isNew = known.size && !known.has(button.dataset.key) && !button.dataset.minimized;
    if (isNew) button.classList.add('fresh');
  }
  known = new Set(keys);
  $('#tooltip').hidden = true;
  applyZoom();
}

function drawPicture(id, picture) {
  const canvas = document.createElement('canvas');
  const scale = 160 / Math.max(picture.width, picture.height);
  canvas.width = picture.width * scale;
  canvas.height = picture.height * scale;
  const context = canvas.getContext('2d');
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  $(`#dock [data-minimized="${id}"] span`).replaceWith(canvas);
}

/* ---------- Magnification ---------- */

let pointerX = null;
const strength = new SpringValue(0, { duration: 0.22, bounce: 0 }, applyZoom);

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
  return { cells, total };
}

/** Where a resting point ends up once the dock has grown around it. */
function grownPosition(items, focus) {
  const { cells } = dockLayout(items, focus);
  const cell = cells.findLast((other) => other.start <= focus) ?? cells[0];
  return cell.left + (focus - cell.start) * cell.zoom;
}

/**
 * The icon under the pointer must stay under it while the dock grows. So we search for the
 * resting point that lands exactly on the pointer.
 */
function applyZoom() {
  const items = $$('#dock > :is(button, i)');
  if (pointerX === null || strength.value < 0.002) {
    items.forEach((item) => item.style.removeProperty('--zoom'));
    return;
  }
  const goal = (pointerX - innerWidth / 2) / iconSize;
  let low = 0;
  let high = dockLayout(items, 0).total;
  for (let i = 0; i < 14; i++) {
    const middle = (low + high) / 2;
    if (grownPosition(items, middle) < goal) low = middle;
    else high = middle;
  }
  const { cells } = dockLayout(items, low);
  items.forEach((item, i) => item.style.setProperty('--zoom', cells[i].zoom.toFixed(4)));
}

function onMove(event) {
  if (event.pointerType === 'touch' || isSmallScreen() || dragging) return;
  if (prefs.dockMagnify && !reducedMotion()) {
    pointerX = event.clientX;
    if (strength.target !== 1) strength.to(1);
    applyZoom();
  }
  const button = event.target.closest('button');
  const tooltip = $('#tooltip');
  tooltip.hidden = !button || !$('#dock-menu').hidden || !$('#stack').hidden;
  if (!tooltip.hidden) showTooltip(button, button.getAttribute('aria-label'));
}

function showTooltip(button, text) {
  const tooltip = $('#tooltip');
  const box = button.getBoundingClientRect();
  tooltip.hidden = false;
  tooltip.textContent = text;
  tooltip.style.left = `${box.left + box.width / 2}px`;
  tooltip.style.top = `${box.bottom - iconSize * Number(button.style.getPropertyValue('--zoom') || 1) - 12}px`;
}

function settle() {
  $('#tooltip').hidden = true;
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
  const isNew = !windows.has(id);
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
  const { items } = folders.downloads;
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
  const entry = (label, action, value = '') =>
    `<button role="menuitem" ${on(action, value)}><span>${label}</span></button>`;
  const line = '<hr>';
  let items = '';
  if (button.dataset.action === 'dock:open') {
    const pinned = pinnedApps().includes(id);
    items = entry(windows.has(id) ? 'Show' : 'Open', 'dock:open', id);
    if (!FIXED.includes(id))
      items += entry(pinned ? 'Remove from Dock' : 'Keep in Dock', 'dock:pin', id);
    if (windows.has(id))
      items += line + entry('Minimize', 'window:minimize', id) + entry('Quit', 'window:close', id);
    items += line;
  } else if (button.dataset.key === 'trash') {
    items = entry('Open', 'files:go', 'trash');
    if (folders.trash.items.length) items += entry('Empty Trash…', 'files:empty-ask');
    items += line;
  }
  closePopovers();
  togglePopover('#dock-menu');
  const menu = $('#dock-menu');
  menu.innerHTML =
    items +
    entry(`Turn Hiding ${prefs.dockHide ? 'Off' : 'On'}`, 'dock:toggle-hide') +
    entry(`Turn Magnification ${prefs.dockMagnify ? 'Off' : 'On'}`, 'dock:toggle-magnify') +
    line +
    entry('Dock Settings…', 'settings:open', 'dock');
  const box = button.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(box.left + box.width / 2 - menu.offsetWidth / 2, innerWidth - menu.offsetWidth - 8))}px`;
  menu.style.bottom = `${innerHeight - box.top + 14}px`;
  $('#tooltip').hidden = true;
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
  change();
  if (reducedMotion()) return;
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
  addLens(dock);
  dock.addEventListener('pointermove', onMove);
  dock.addEventListener('pointerleave', settle);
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
