import { registerActions } from '../core/actions.js';
import { $, $$, isSmallScreen, on } from '../core/dom.js';
import { prefs, reducedMotion, setPref } from '../core/prefs.js';
import { folderIcon, trashIcon } from '../art/icons.js';
import { appName, iconFor } from '../data/apps.js';
import { dockApps, systemApps } from '../data/system-apps.js';
import { closePopovers, togglePopover } from './overlays.js';
import { openWindow, windows } from './windows.js';

/** Icon spacing as measured against the icon size. */
const GAP = 0.15;
const REACH = 3.1;
const GROWTH = 0.75;

const dockButton = (id) =>
  `<button ${on('dock:open', id)} class="${windows.has(id) ? 'running' : ''}" aria-label="${appName(id)}">${iconFor(id)}</button>`;

export function renderDock() {
  const pinned = [...dockApps];
  if (prefs.mode === 'developer') pinned.splice(-1, 0, 'terminal');
  const others = [...new Set([...prefs.installed, ...windows.keys()])].filter(
    (id) => !pinned.includes(id) && !systemApps[id]?.hidden,
  );
  const dock = $('#dock');
  dock.innerHTML = `${pinned.map(dockButton).join('')}${others.length ? `<i></i>${others.map(dockButton).join('')}` : ''}<i></i>
    <button ${on('files:go', 'downloads')} aria-label="Downloads">${folderIcon('downloads')}</button>
    <button ${on('dock:trash')} aria-label="Trash">${trashIcon()}</button>`;
  const count = $$('button', dock).length;
  const room = (innerWidth - 70) / (count * (1 + GAP) + 0.7);
  const size = isSmallScreen() ? 50 : Math.min(prefs.dockSize, room);
  document.documentElement.style.setProperty('--dock-icon', `${size}px`);
  document.body.classList.toggle('dock-hides', prefs.dockHide);
  $('#tooltip').hidden = true;
}

function magnify(event) {
  if (event.pointerType === 'touch' || isSmallScreen()) return;
  const buttons = $$('#dock button');
  if (prefs.dockMagnify && !reducedMotion()) {
    const reach = parseFloat(getComputedStyle($('#dock')).getPropertyValue('--dock-icon')) * REACH;
    for (const button of buttons) {
      const box = button.getBoundingClientRect();
      const distance = Math.min(1, Math.abs(event.clientX - box.left - box.width / 2) / reach);
      button.style.setProperty('--zoom', 1 + GROWTH * Math.cos((distance * Math.PI) / 2) ** 2);
    }
  }
  const button = event.target.closest('button');
  const tooltip = $('#tooltip');
  tooltip.hidden = !button || !$('#dock-menu').hidden;
  if (!tooltip.hidden) {
    const box = button.getBoundingClientRect();
    tooltip.textContent = button.getAttribute('aria-label');
    tooltip.style.left = `${box.left + box.width / 2}px`;
    const size = parseFloat(getComputedStyle($('#dock')).getPropertyValue('--dock-icon'));
    const grown = prefs.dockMagnify && !reducedMotion() ? 1 + GROWTH : 1;
    tooltip.style.top = `${box.bottom - size * grown - 12}px`;
  }
}

function settle() {
  $('#tooltip').hidden = true;
  $$('#dock button').forEach((button) => button.style.removeProperty('--zoom'));
}

/** A launching app jumps once, like a ball. */
function bounce(id) {
  if (reducedMotion()) return;
  $(`#dock [data-value="${id}"]`)?.animate(
    [
      { transform: 'none', easing: 'cubic-bezier(.2,.7,.4,1)' },
      { transform: 'translateY(-46%)', offset: 0.42, easing: 'cubic-bezier(.6,0,.8,.3)' },
      { transform: 'none', offset: 0.8, easing: 'ease-out' },
      { transform: 'translateY(-7%)', offset: 0.9, easing: 'ease-in' },
      { transform: 'none' },
    ],
    { duration: 620 },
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

function showMenu(event) {
  const button = event.target.closest('#dock button');
  if (!button) return;
  event.preventDefault();
  const id = button.dataset.value;
  const isApp = button.dataset.action === 'dock:open';
  const running = windows.has(id);
  const items = isApp
    ? `<button ${on('dock:open', id)}><span>${running ? 'Show' : 'Open'}</span></button>${running ? `<button ${on('window:minimize', id)}><span>Minimize</span></button><hr><button ${on('window:close', id)}><span>Quit</span></button>` : ''}<hr>`
    : '';
  closePopovers();
  togglePopover('#dock-menu');
  const menu = $('#dock-menu');
  menu.innerHTML = `${items}<button ${on('dock:toggle-hide')}><span>Turn Hiding ${prefs.dockHide ? 'Off' : 'On'}</span></button><button ${on('dock:toggle-magnify')}><span>Turn Magnification ${prefs.dockMagnify ? 'Off' : 'On'}</span></button><hr><button ${on('settings:open', 'dock')}><span>Dock Settings…</span></button>`;
  const box = button.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(box.left + box.width / 2 - menu.offsetWidth / 2, innerWidth - menu.offsetWidth - 8))}px`;
  menu.style.bottom = `${innerHeight - box.top + 14}px`;
  $('#tooltip').hidden = true;
}

export function initDock({ onTrash }) {
  const dock = $('#dock');
  dock.addEventListener('pointermove', magnify);
  dock.addEventListener('pointerleave', settle);
  dock.addEventListener('contextmenu', showMenu);
  addEventListener('resize', renderDock);
  registerActions({
    'dock:open': openFromDock,
    'dock:trash': onTrash,
    'dock:toggle-hide': () => setPref('dockHide', !prefs.dockHide),
    'dock:toggle-magnify': () => setPref('dockMagnify', !prefs.dockMagnify),
  });
}
