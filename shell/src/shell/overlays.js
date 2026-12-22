import { registerActions, onBeforeAction } from '../core/actions.js';
import { $, $$ } from '../core/dom.js';
import { reducedMotion } from '../core/prefs.js';

/** Panels that hang from the menu bar. Only one is open at a time. */
const popovers = ['#menu', '#control-center', '#notification-center', '#dock-menu'];

export function closePopovers(except) {
  for (const selector of popovers) {
    const panel = $(selector);
    if (selector === except || panel.hidden || panel.dataset.leaving) continue;
    if (reducedMotion() || selector === '#menu') {
      panel.hidden = true;
      continue;
    }
    panel.dataset.leaving = 'true';
    panel
      .animate([{ opacity: 1 }, { opacity: 0, transform: panel.dataset.exit ?? 'none' }], {
        duration: 160,
        easing: 'ease-in',
      })
      .finished.catch(() => {})
      .then(() => {
        if (!panel.dataset.leaving) return;
        delete panel.dataset.leaving;
        panel.hidden = true;
      });
  }
  $$('#menu-bar [aria-expanded=true]').forEach((b) => b.setAttribute('aria-expanded', 'false'));
}

/** Opens a panel, or closes it when it is already open. Returns true when it opened. */
export function togglePopover(selector, trigger) {
  const panel = $(selector);
  const isOpen = !panel.hidden && !panel.dataset.leaving;
  closePopovers();
  if (isOpen) return false;
  delete panel.dataset.leaving;
  panel.getAnimations().forEach((animation) => animation.cancel());
  panel.hidden = false;
  trigger?.setAttribute('aria-expanded', 'true');
  return true;
}

export function openLayer(html, { dim = false } = {}) {
  const layer = $('#layer');
  layer.innerHTML = html;
  layer.classList.toggle('dim', dim);
  layer.hidden = false;
}

export function closeLayer() {
  $('#layer').hidden = true;
  $('#layer').innerHTML = '';
}

export const layerIsOpen = () => !$('#layer').hidden;

export function initOverlays() {
  onBeforeAction((event, element) => {
    if (element?.closest('#menu, #dock-menu')) closePopovers();
    else if (!event.target.closest('.popover, #menu-bar, .banner')) closePopovers();
    if (event.target.id === 'layer' || event.target.dataset.backdrop === 'true') closeLayer();
  });
  registerActions({ 'layer:close': closeLayer });
}
