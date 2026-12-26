/**
 * Room in the menu bar. When the display is too narrow for all signs, some go behind an arrow,
 * which opens them with their names. Whoever watches this computer is never hidden.
 */
import { registerActions } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { tuckedSigns } from '../data/overflow.js';
import { openPanel, redrawPanel } from './bar-panel.js';

/** Those that may go, the first ones first. */
const ORDER = [
  'menu-access',
  'menu-monitor',
  'menu-focus',
  'menu-search',
  'menu-input',
  'menu-vpn',
  'menu-sound',
  'menu-airplane',
  'activity',
  'menu-battery',
  'menu-wifi',
];
/** The titles of the menus and the signs do not touch each other. */
const GAP = 10;
let sizes;

const isShown = (button) => !button.hidden && getComputedStyle(button).display !== 'none';

function widthOf(element) {
  const { marginLeft, marginRight } = getComputedStyle(element);
  return element.offsetWidth + parseFloat(marginLeft) + parseFloat(marginRight);
}

function fit() {
  const bar = $('#menu-bar');
  const arrow = $('#menu-rest');
  const before = $$('.tucked', bar);
  before.forEach((button) => button.classList.remove('tucked'));
  arrow.hidden = false;
  const arrowWidth = widthOf(arrow);
  arrow.hidden = true;
  const signs = [...bar.children]
    .filter((element) => !element.matches('.grow') && isShown(element))
    .map((element) => ({
      id: element.id,
      width: widthOf(element),
      rank: ORDER.indexOf(element.id) + 1,
    }));
  const { paddingLeft, paddingRight } = getComputedStyle(bar);
  const room = bar.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight) - GAP;
  const tucked = tuckedSigns(signs, room, arrowWidth);
  for (const id of tucked) $(`#${id}`).classList.add('tucked');
  arrow.hidden = !tucked.size;
  redrawPanel('signs');
}

const row = (button) =>
  `<button ${on(button.dataset.action, button.dataset.value)} data-key="${button.id}"><span class="sign">${button.innerHTML}</span><span>${esc(button.getAttribute('aria-label') ?? button.textContent)}</span></button>`;

const signs = () => $$('#menu-bar .tucked').filter((button) => !button.hidden);

export function initBarRoom() {
  registerActions({
    'bar:rest': (_, element) =>
      openPanel(
        'signs',
        element,
        () => `<div class="bar-signs" data-closes>${signs().map(row).join('')}</div>`,
        {
          label: 'More icons',
        },
      ),
  });
  const bar = $('#menu-bar');
  sizes = new ResizeObserver(fit);
  const watchAll = () => [bar, ...bar.children].forEach((element) => sizes.observe(element));
  watchAll();
  new MutationObserver((changes) => {
    if (changes.some(({ type }) => type === 'childList')) watchAll();
    // One behind the arrow has no size that could change.
    if (changes.some(({ target }) => target.matches('.tucked'))) fit();
  }).observe(bar, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['hidden'],
  });
}
